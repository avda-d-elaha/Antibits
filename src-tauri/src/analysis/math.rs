use crate::analysis::types::{ByteFrequencyEntry, EntropyWindowPoint, StatisticalRandomnessReport};
use std::f64::consts::PI;

const MINHASH_NUM_HASHES: usize = 64;
const MAX_ENTROPY_POINTS: usize = 160;

/// Computes exact Shannon entropy H(X) = -Σ p(x) * log2(p(x)) in bits/byte (0.0..=8.0).
pub fn shannon_entropy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &b in bytes {
        counts[b as usize] += 1;
    }
    shannon_entropy_from_histogram(&counts, bytes.len() as u64)
}

pub fn shannon_entropy_from_histogram(counts: &[u64; 256], total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let total_f = total as f64;
    let mut h = 0.0f64;
    for &c in counts {
        if c > 0 {
            let p = c as f64 / total_f;
            h -= p * p.log2();
        }
    }
    h.clamp(0.0, 8.0)
}

/// Computes full statistical randomness diagnostics: Shannon entropy, sliding-window entropy
/// waveform, Pearson's χ² uniformity test, lag-1 serial autocorrelation, and Monte Carlo π
/// estimation on 24-bit coordinate pairs.
pub fn compute_statistical_report(bytes: &[u8]) -> StatisticalRandomnessReport {
    let total = bytes.len() as u64;
    let mut counts = [0u64; 256];
    let mut printable = 0u64;

    for &b in bytes {
        counts[b as usize] += 1;
        if (0x20..=0x7E).contains(&b) || b == b'\t' || b == b'\n' || b == b'\r' {
            printable += 1;
        }
    }

    let entropy = shannon_entropy_from_histogram(&counts, total);
    let normalized_entropy = (entropy / 8.0).clamp(0.0, 1.0);

    let packing_assessment = if total == 0 {
        "Empty File".to_string()
    } else if entropy >= 7.55 {
        "Likely Packed / Encrypted".to_string()
    } else if entropy >= 7.05 {
        "High Density / Compressed".to_string()
    } else if entropy >= 5.2 {
        "Compiled Code / Structured Binary".to_string()
    } else {
        "Low Entropy / Plaintext or Sparse".to_string()
    };

    // Pearson's Chi-Square uniformity test against uniform distribution E = N / 256 (df = 255)
    let (chi_square, chi_z, chi_interp) = if total == 0 {
        (0.0, 0.0, "Insufficient data".to_string())
    } else {
        let expected = total as f64 / 256.0;
        let mut chi = 0.0f64;
        for &c in &counts {
            let diff = c as f64 - expected;
            chi += (diff * diff) / expected;
        }
        // Normal approximation for df=255: mean=255, variance=510
        let z = (chi - 255.0) / 510.0f64.sqrt();
        let interp = if z.abs() <= 2.58 {
            "Consistent with uniform random / encrypted byte stream (p > 0.01)".to_string()
        } else if chi < 600.0 {
            "Mildly skewed distribution (compressed or dense binary)".to_string()
        } else {
            "Strongly non-uniform (structured executable, headers, or plaintext)".to_string()
        };
        (chi, z, interp)
    };

    // Lag-1 serial autocorrelation between consecutive bytes (x_i, x_{i+1})
    let serial_autocorrelation = compute_serial_autocorrelation(bytes);

    // Monte Carlo π estimation using 6-byte (24-bit X, 24-bit Y) tuples
    let (mc_pi, mc_err_pct) = compute_monte_carlo_pi(bytes);

    let unique_byte_values = counts.iter().filter(|&&c| c > 0).count();
    let null_byte_ratio = if total > 0 {
        counts[0] as f64 / total as f64
    } else {
        0.0
    };
    let ascii_printable_ratio = if total > 0 {
        printable as f64 / total as f64
    } else {
        0.0
    };

    let mut ranked: Vec<(u8, u64)> = counts
        .iter()
        .enumerate()
        .filter(|(_, &c)| c > 0)
        .map(|(i, &c)| (i as u8, c))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let top_bytes: Vec<ByteFrequencyEntry> = ranked
        .into_iter()
        .take(8)
        .map(|(byte, count)| ByteFrequencyEntry {
            byte,
            hex: format!("0x{byte:02X}"),
            count,
            ratio: if total > 0 {
                count as f64 / total as f64
            } else {
                0.0
            },
        })
        .collect();

    let entropy_curve = compute_entropy_curve(bytes, MAX_ENTROPY_POINTS);

    StatisticalRandomnessReport {
        shannon_entropy: round4(entropy),
        normalized_entropy: round4(normalized_entropy),
        packing_assessment,
        chi_square: round2(chi_square),
        chi_square_z_score: round2(chi_z),
        chi_square_interpretation: chi_interp,
        serial_autocorrelation: round4(serial_autocorrelation),
        monte_carlo_pi_estimate: round4(mc_pi),
        monte_carlo_pi_error_pct: round2(mc_err_pct),
        unique_byte_values,
        null_byte_ratio: round4(null_byte_ratio),
        ascii_printable_ratio: round4(ascii_printable_ratio),
        top_bytes,
        entropy_curve,
    }
}

fn compute_entropy_curve(bytes: &[u8], max_points: usize) -> Vec<EntropyWindowPoint> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let window_size = (bytes.len() / max_points.max(1)).max(256).min(bytes.len());
    let mut curve = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() && curve.len() < max_points {
        let end = (offset + window_size).min(bytes.len());
        let slice = &bytes[offset..end];
        curve.push(EntropyWindowPoint {
            offset: offset as u64,
            size: slice.len() as u64,
            entropy: round4(shannon_entropy(slice)),
        });
        offset = end;
    }
    curve
}

fn compute_serial_autocorrelation(bytes: &[u8]) -> f64 {
    if bytes.len() < 2 {
        return 0.0;
    }
    let n = bytes.len() as f64;
    let mut sum_x = 0.0f64;
    let mut sum_x2 = 0.0f64;
    let mut sum_xy = 0.0f64;
    for i in 0..bytes.len() {
        let x = bytes[i] as f64;
        let y = bytes[(i + 1) % bytes.len()] as f64;
        sum_x += x;
        sum_x2 += x * x;
        sum_xy += x * y;
    }
    let denom = n * sum_x2 - sum_x * sum_x;
    if denom.abs() < 1e-12 {
        return 0.0;
    }
    ((n * sum_xy - sum_x * sum_x) / denom).clamp(-1.0, 1.0)
}

fn compute_monte_carlo_pi(bytes: &[u8]) -> (f64, f64) {
    let pairs = bytes.len() / 6;
    if pairs == 0 {
        return (0.0, 100.0);
    }
    let max_coord = 16_777_215.0f64; // 2^24 - 1
    let mut inside = 0u64;
    for chunk in bytes.chunks_exact(6) {
        let x = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        let y = ((chunk[3] as u32) << 16) | ((chunk[4] as u32) << 8) | (chunk[5] as u32);
        let nx = x as f64 / max_coord;
        let ny = y as f64 / max_coord;
        if nx * nx + ny * ny <= 1.0 {
            inside += 1;
        }
    }
    let estimate = 4.0 * (inside as f64 / pairs as f64);
    let err_pct = ((estimate - PI).abs() / PI) * 100.0;
    (estimate, err_pct)
}

/// Computes a 64-signature MinHash sketch over 4-byte k-grams for fast O(N) Jaccard structural
/// binary similarity estimation without O(N²) diff memory blowup.
pub fn compute_minhash_signature(bytes: &[u8]) -> [u64; MINHASH_NUM_HASHES] {
    let mut sig = [u64::MAX; MINHASH_NUM_HASHES];
    if bytes.len() < 4 {
        return sig;
    }
    // Deterministic odd multipliers + salts derived from SplitMix64 constants
    let mut a_coeff = [0u64; MINHASH_NUM_HASHES];
    let mut b_coeff = [0u64; MINHASH_NUM_HASHES];
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    for i in 0..MINHASH_NUM_HASHES {
        seed = splitmix64(seed);
        a_coeff[i] = seed | 1;
        seed = splitmix64(seed);
        b_coeff[i] = seed;
    }

    // Step size keeps very large files fast while preserving dense sampling
    let step = if bytes.len() > 2 * 1024 * 1024 { 4 } else { 1 };
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        let gram = u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as u64;
        let base_h = splitmix64(gram ^ 0xA076_1D64_78BD_642F);
        for k in 0..MINHASH_NUM_HASHES {
            let h = a_coeff[k].wrapping_mul(base_h).wrapping_add(b_coeff[k]);
            if h < sig[k] {
                sig[k] = h;
            }
        }
        i += step;
    }
    sig
}

pub fn minhash_jaccard(
    sig_a: &[u64; MINHASH_NUM_HASHES],
    sig_b: &[u64; MINHASH_NUM_HASHES],
) -> f64 {
    let matches = sig_a
        .iter()
        .zip(sig_b.iter())
        .filter(|(a, b)| a == b && **a != u64::MAX)
        .count();
    let valid = sig_a
        .iter()
        .zip(sig_b.iter())
        .filter(|(a, b)| **a != u64::MAX || **b != u64::MAX)
        .count();
    if valid == 0 {
        return 0.0;
    }
    round4(matches as f64 / valid as f64)
}

/// Computes 256-dimensional byte-histogram Cosine similarity in [0.0, 1.0].
pub fn byte_histogram_cosine(bytes_a: &[u8], bytes_b: &[u8]) -> f64 {
    if bytes_a.is_empty() || bytes_b.is_empty() {
        return 0.0;
    }
    let mut ca = [0u64; 256];
    let mut cb = [0u64; 256];
    for &b in bytes_a {
        ca[b as usize] += 1;
    }
    for &b in bytes_b {
        cb[b as usize] += 1;
    }
    let mut dot = 0.0f64;
    let mut norm_a = 0.0f64;
    let mut norm_b = 0.0f64;
    for i in 0..256 {
        let a = ca[i] as f64;
        let b = cb[i] as f64;
        dot += a * b;
        norm_a += a * a;
        norm_b += b * b;
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    round4((dot / (norm_a.sqrt() * norm_b.sqrt())).clamp(0.0, 1.0))
}

pub fn prefix_byte_match_ratio(bytes_a: &[u8], bytes_b: &[u8]) -> f64 {
    let max_len = bytes_a.len().max(bytes_b.len());
    if max_len == 0 {
        return 1.0;
    }
    let matched = bytes_a
        .iter()
        .zip(bytes_b.iter())
        .filter(|(a, b)| a == b)
        .count();
    round4(matched as f64 / max_len as f64)
}

pub fn set_jaccard_similarity(set_a: &[String], set_b: &[String]) -> Option<f64> {
    if set_a.is_empty() && set_b.is_empty() {
        return None;
    }
    use std::collections::HashSet;
    let a: HashSet<&str> = set_a.iter().map(String::as_str).collect();
    let b: HashSet<&str> = set_b.iter().map(String::as_str).collect();
    let inter = a.intersection(&b).count();
    let union = a.union(&b).count();
    if union == 0 {
        None
    } else {
        Some(round4(inter as f64 / union as f64))
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shannon_entropy_matches_exact_information_theory_bounds() {
        // Constant byte stream -> 0.0 bits/byte
        let zeros = vec![0u8; 4096];
        assert_eq!(shannon_entropy(&zeros), 0.0);

        // Uniform 256 byte stream -> exactly 8.0 bits/byte
        let mut uniform = Vec::with_capacity(256 * 16);
        for _ in 0..16 {
            for b in 0u8..=255 {
                uniform.push(b);
            }
        }
        assert!((shannon_entropy(&uniform) - 8.0).abs() < 1e-9);

        // Two equiprobable symbols -> exactly 1.0 bit/byte
        let binary: Vec<u8> = (0..1024).map(|i| if i % 2 == 0 { 0 } else { 1 }).collect();
        assert!((shannon_entropy(&binary) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn statistical_report_detects_uniform_vs_plaintext() {
        // Deterministic pseudo-random PRNG bytes
        let mut rng = 0x1234_5678_9ABC_DEF0u64;
        let mut prng_bytes = Vec::with_capacity(24_000);
        for _ in 0..3_000 {
            rng = splitmix64(rng);
            prng_bytes.extend_from_slice(&rng.to_le_bytes());
        }
        let rand_rep = compute_statistical_report(&prng_bytes);
        assert!(rand_rep.shannon_entropy > 7.9);
        assert!(rand_rep.chi_square_z_score.abs() < 4.0);
        assert!(rand_rep.monte_carlo_pi_error_pct < 8.0);
        assert!(rand_rep.serial_autocorrelation.abs() < 0.1);

        let text = b"Antibits authorized offline binary diagnostics. ".repeat(400);
        let text_rep = compute_statistical_report(&text);
        assert!(text_rep.shannon_entropy < 5.0);
        assert!(text_rep.ascii_printable_ratio > 0.99);
        assert!(text_rep.chi_square > 10_000.0);
    }

    #[test]
    fn minhash_and_cosine_distinguish_similar_vs_unrelated_binaries() {
        let mut base = Vec::with_capacity(8192);
        let mut s = 42u64;
        for _ in 0..1024 {
            s = splitmix64(s);
            base.extend_from_slice(&s.to_le_bytes());
        }
        let mut patched = base.clone();
        // Flip 64 bytes (~0.8% patch)
        for byte in patched.iter_mut().take(64) {
            *byte ^= 0xAA;
        }
        let unrelated = vec![0x41u8; 8192];

        let sig_a = compute_minhash_signature(&base);
        let sig_p = compute_minhash_signature(&patched);
        let sig_u = compute_minhash_signature(&unrelated);

        let sim_patched = minhash_jaccard(&sig_a, &sig_p);
        let sim_unrelated = minhash_jaccard(&sig_a, &sig_u);
        assert!(sim_patched > 0.90, "expected >0.90, got {sim_patched}");
        assert!(sim_unrelated < 0.05, "expected <0.05, got {sim_unrelated}");
        assert!(byte_histogram_cosine(&base, &patched) > 0.99);
    }
}
