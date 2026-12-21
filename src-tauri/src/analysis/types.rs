use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntropyWindowPoint {
    pub offset: u64,
    pub size: u64,
    pub entropy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ByteFrequencyEntry {
    pub byte: u8,
    pub hex: String,
    pub count: u64,
    pub ratio: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticalRandomnessReport {
    pub shannon_entropy: f64,
    pub normalized_entropy: f64,
    pub packing_assessment: String,
    pub chi_square: f64,
    pub chi_square_z_score: f64,
    pub chi_square_interpretation: String,
    pub serial_autocorrelation: f64,
    pub monte_carlo_pi_estimate: f64,
    pub monte_carlo_pi_error_pct: f64,
    pub unique_byte_values: usize,
    pub null_byte_ratio: f64,
    pub ascii_printable_ratio: f64,
    pub top_bytes: Vec<ByteFrequencyEntry>,
    pub entropy_curve: Vec<EntropyWindowPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeMitigations {
    pub aslr: bool,
    pub high_entropy_va: bool,
    pub dep_nx: bool,
    pub cfg: bool,
    pub no_seh: bool,
    pub force_integrity: bool,
    pub app_container: bool,
    pub terminal_server_aware: bool,
    pub mitigation_score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeSectionReport {
    pub name: String,
    pub virtual_address: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub characteristics: u32,
    pub permissions: String,
    pub entropy: f64,
    pub anomalies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeImportDll {
    pub dll_name: String,
    pub function_count: usize,
    pub functions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeStructureSummary {
    pub is_pe: bool,
    pub format_label: String,
    pub machine: String,
    pub subsystem: String,
    pub is_dll: bool,
    pub timestamp_utc: Option<String>,
    pub entry_point_rva: u32,
    pub image_base: u64,
    pub section_count: usize,
    pub header_checksum: u32,
    pub computed_checksum: u32,
    pub checksum_valid: bool,
    pub overlay_offset: Option<u64>,
    pub overlay_size: u64,
    pub authenticode_status: Option<String>,
    pub imphash_sha256: Option<String>,
    pub mitigations: PeMitigations,
    pub sections: Vec<PeSectionReport>,
    pub imports: Vec<PeImportDll>,
    pub total_imported_functions: usize,
    pub exports: Vec<String>,
    pub total_exported_functions: usize,
    pub anomalies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinaryMathReport {
    pub file_path: String,
    pub file_name: String,
    pub file_size: u64,
    pub analyzed_bytes: u64,
    pub truncated_for_analysis: bool,
    pub sha256: String,
    pub magic_signature: String,
    pub statistics: StatisticalRandomnessReport,
    pub pe: Option<PeStructureSummary>,
    pub analysis_duration_ms: u64,
    pub analyzed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionEntropyDelta {
    pub section_name: String,
    pub entropy_a: Option<f64>,
    pub entropy_b: Option<f64>,
    pub delta: Option<f64>,
    pub raw_size_a: Option<u32>,
    pub raw_size_b: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinarySimilarityReport {
    pub path_a: String,
    pub path_b: String,
    pub size_a: u64,
    pub size_b: u64,
    pub sha256_a: String,
    pub sha256_b: String,
    pub exact_identical: bool,
    pub minhash_jaccard_similarity: f64,
    pub byte_cosine_similarity: f64,
    pub prefix_byte_match_ratio: f64,
    pub entropy_delta: f64,
    pub import_jaccard_similarity: Option<f64>,
    pub export_jaccard_similarity: Option<f64>,
    pub section_deltas: Vec<SectionEntropyDelta>,
    pub verdict: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HexLine {
    pub offset: u64,
    pub hex_bytes: String,
    pub ascii: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HexPageResponse {
    pub file_path: String,
    pub file_size: u64,
    pub offset: u64,
    pub page_size: usize,
    pub bytes_read: usize,
    pub lines: Vec<HexLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedStringItem {
    pub offset: u64,
    pub encoding: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedStringsResponse {
    pub file_path: String,
    pub min_length: usize,
    pub scanned_bytes: u64,
    pub truncated: bool,
    pub total_matched: usize,
    pub items: Vec<ExtractedStringItem>,
}
