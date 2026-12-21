use crate::ai::types::{AiModelDescriptor, AiModelDetails, AiRuntimeStatus};
use crate::configuration::AppSettings;
use crate::diagnostics::AppErrorPayload;
use crate::discovery::prober::decode_chunked_body;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ParsedEndpoint {
    pub host: String,
    pub port: u16,
    pub display_url: String,
}

/// Validates and parses the configured local AI runtime endpoint.
/// When `local_only_operation` is true, strictly restricts host to loopback
/// (`127.0.0.1`, `localhost`, or `[::1]`) — never leaks project data remotely!
pub fn parse_and_validate_endpoint(
    raw_endpoint: &str,
    local_only: bool,
) -> Result<ParsedEndpoint, AppErrorPayload> {
    let trimmed = raw_endpoint.trim().trim_end_matches('/');
    let effective = if trimmed.is_empty() {
        "http://127.0.0.1:11434"
    } else {
        trimmed
    };

    let without_scheme = effective.strip_prefix("http://").ok_or_else(|| {
        AppErrorPayload::new(
            "AI_ENDPOINT_SCHEME_UNSUPPORTED",
            "Local Ollama endpoint must use http:// on loopback (e.g., http://127.0.0.1:11434).",
            format!("Unsupported scheme in endpoint: '{effective}'"),
            "Set Local Runtime Endpoint to http://127.0.0.1:11434 in Settings -> AI.",
            false,
        )
    })?;

    let host_port = without_scheme.split('/').next().unwrap_or("");
    let (host, port) = if let Some(rest) = host_port.strip_prefix('[') {
        let Some((h, after)) = rest.split_once(']') else {
            return Err(AppErrorPayload::new(
                "AI_ENDPOINT_INVALID",
                "Malformed IPv6 host in AI endpoint.",
                format!("Invalid bracketed host: '{effective}'"),
                "Use http://127.0.0.1:11434.",
                false,
            ));
        };
        let p = after
            .strip_prefix(':')
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(11434);
        (h.to_string(), p)
    } else if let Some((h, p_str)) = host_port.rsplit_once(':') {
        let p = p_str.parse::<u16>().map_err(|_| {
            AppErrorPayload::new(
                "AI_ENDPOINT_PORT_INVALID",
                "Invalid port number in AI runtime endpoint.",
                format!("Could not parse port from '{effective}'"),
                "Use a valid port such as http://127.0.0.1:11434.",
                false,
            )
        })?;
        (h.to_string(), p)
    } else {
        (host_port.to_string(), 11434)
    };

    let is_loopback = host.eq_ignore_ascii_case("127.0.0.1")
        || host.eq_ignore_ascii_case("localhost")
        || host == "::1";

    if local_only && !is_loopback {
        return Err(AppErrorPayload::new(
            "AI_LOCAL_ONLY_VIOLATION",
            "Local-Only mode blocks connecting to external AI endpoints.",
            format!("Rejected non-loopback AI host '{host}' while local_only_operation=true."),
            "Use http://127.0.0.1:11434 to keep all project context strictly local.",
            false,
        ));
    }

    if host.is_empty() {
        return Err(AppErrorPayload::new(
            "AI_ENDPOINT_INVALID",
            "AI runtime host cannot be empty.",
            format!("Empty host in '{effective}'"),
            "Set Local Runtime Endpoint to http://127.0.0.1:11434.",
            false,
        ));
    }

    Ok(ParsedEndpoint {
        host: if host.eq_ignore_ascii_case("localhost") {
            "127.0.0.1".to_string()
        } else {
            host
        },
        port,
        display_url: effective.to_string(),
    })
}

fn connect_endpoint(
    ep: &ParsedEndpoint,
    connect_timeout_ms: u64,
) -> Result<TcpStream, AppErrorPayload> {
    let addr_str = format!("{}:{}", ep.host, ep.port);
    let sock_addr: SocketAddr = addr_str
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
        .ok_or_else(|| {
            AppErrorPayload::new(
                "AI_ENDPOINT_RESOLVE_FAILED",
                "Could not resolve local AI runtime address.",
                format!("Failed resolving {addr_str}"),
                "Verify endpoint is http://127.0.0.1:11434.",
                true,
            )
        })?;

    TcpStream::connect_timeout(&sock_addr, Duration::from_millis(connect_timeout_ms)).map_err(|err| {
        AppErrorPayload::new(
            "AI_RUNTIME_UNREACHABLE",
            "Local Ollama runtime is not reachable on the configured loopback endpoint.",
            format!("TCP connect to {addr_str} failed: {err}"),
            "Start your existing Ollama service locally and click Refresh Runtime. Antibits never auto-installs models.",
            true,
        )
    })
}

fn http_json_request(
    ep: &ParsedEndpoint,
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout_ms: u64,
) -> Result<(u16, String), AppErrorPayload> {
    let mut stream = connect_endpoint(ep, timeout_ms.min(4_000))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms)));

    let body_bytes = body.unwrap_or("").as_bytes();
    let req = if body.is_some() {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            ep.host,
            ep.port,
            body_bytes.len()
        )
    } else {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
            ep.host, ep.port
        )
    };

    stream.write_all(req.as_bytes()).map_err(|e| {
        AppErrorPayload::new(
            "AI_HTTP_WRITE_FAILED",
            "Failed sending request to local Ollama runtime.",
            e.to_string(),
            "Verify Ollama is running locally and retry.",
            true,
        )
    })?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).map_err(|e| {
            AppErrorPayload::new(
                "AI_HTTP_WRITE_FAILED",
                "Failed sending request payload to local Ollama runtime.",
                e.to_string(),
                "Retry the request.",
                true,
            )
        })?;
    }
    let _ = stream.flush();

    let mut raw = Vec::new();
    std::io::Read::by_ref(&mut stream)
        .take(512_000)
        .read_to_end(&mut raw)
        .map_err(|e| {
            AppErrorPayload::new(
                "AI_HTTP_READ_FAILED",
                "Failed reading response from local Ollama runtime.",
                e.to_string(),
                "Verify Ollama is responsive and retry.",
                true,
            )
        })?;

    let text = String::from_utf8_lossy(&raw).to_string();
    let Some((header_part, body_part)) = text.split_once("\r\n\r\n") else {
        return Err(AppErrorPayload::new(
            "AI_HTTP_MALFORMED",
            "Received malformed HTTP response from local AI runtime.",
            "Missing HTTP header/body separator.",
            "Confirm Ollama is listening on the configured port.",
            true,
        ));
    };

    let status_code = header_part
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);

    let is_chunked = header_part
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let decoded = if is_chunked {
        decode_chunked_body(body_part)
    } else {
        body_part.to_string()
    };

    Ok((status_code, decoded))
}

fn find_local_ollama_binary() -> Option<String> {
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let candidate = PathBuf::from(local_app)
            .join("Programs")
            .join("Ollama")
            .join("ollama.exe");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("ollama.exe");
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Explicitly starts an already-installed local `ollama.exe serve` daemon strictly bound to the
/// configured loopback address (`127.0.0.1:<port>`). Only invoked on explicit user click; never
/// installs or downloads any models.
pub fn start_local_ollama_service(
    settings: &AppSettings,
) -> Result<AiRuntimeStatus, AppErrorPayload> {
    let ep = parse_and_validate_endpoint(
        &settings.ai.local_endpoint,
        settings.privacy_security.local_only_operation,
    )?;

    // If already listening, simply return the live probe immediately
    if matches!(
        http_json_request(&ep, "GET", "/api/version", None, 1_500),
        Ok((200, _))
    ) {
        return detect_ollama_runtime(settings);
    }

    let Some(binary) = find_local_ollama_binary() else {
        return Err(AppErrorPayload::new(
            "OLLAMA_NOT_INSTALLED",
            "Ollama is not installed locally on this computer.",
            "Could not locate ollama.exe under %LOCALAPPDATA%\\Programs\\Ollama or PATH.",
            "Install Ollama from Tool Manager or official ollama.com, then click Refresh Runtime.",
            false,
        ));
    };

    let mut cmd = std::process::Command::new(&binary);
    cmd.arg("serve")
        .env("OLLAMA_HOST", format!("{}:{}", ep.host, ep.port))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // Note: CREATE_NO_WINDOW and DETACHED_PROCESS are mutually exclusive on Win32;
        // CREATE_NO_WINDOW + CREATE_NEW_PROCESS_GROUP cleanly runs headless without a console window.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }

    cmd.spawn().map_err(|e| {
        AppErrorPayload::new(
            "OLLAMA_START_FAILED",
            "Could not start the local Ollama background server.",
            format!("Spawning '{binary} serve' failed: {e}"),
            "Start Ollama manually from the Start Menu and click Refresh Runtime.",
            true,
        )
    })?;

    // Wait up to 20 seconds for loopback HTTP API to respond (handles ~10-12s cold GPU discovery)
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if matches!(
            http_json_request(&ep, "GET", "/api/version", None, 2_000),
            Ok((200, _))
        ) {
            break;
        }
        std::thread::sleep(Duration::from_millis(350));
    }

    detect_ollama_runtime(settings)
}

/// Probes existing local Ollama installation & runtime without ever pulling models.
pub fn detect_ollama_runtime(settings: &AppSettings) -> Result<AiRuntimeStatus, AppErrorPayload> {
    let ep = parse_and_validate_endpoint(
        &settings.ai.local_endpoint,
        settings.privacy_security.local_only_operation,
    )?;
    let binary_path = find_local_ollama_binary();
    let installed = binary_path.is_some();

    let supported_capabilities = vec![
        "Project Explanation".to_string(),
        "Report Summarization".to_string(),
        "Error Diagnostics".to_string(),
        "Documentation Drafting".to_string(),
        "Validated Execution Plan Proposals (No Shell)".to_string(),
    ];

    let version = match http_json_request(&ep, "GET", "/api/version", None, 2_500) {
        Ok((200, body)) => serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("version").and_then(|x| x.as_str()).map(String::from)),
        _ => None,
    };

    let tags_res = http_json_request(&ep, "GET", "/api/tags", None, 3_500);
    match tags_res {
        Ok((200, body)) => {
            #[derive(Deserialize)]
            struct TagsResp {
                models: Option<Vec<RawTagModel>>,
            }
            #[derive(Deserialize)]
            struct RawTagModel {
                name: String,
                size: Option<u64>,
                modified_at: Option<String>,
                details: Option<RawTagDetails>,
            }
            #[derive(Deserialize)]
            struct RawTagDetails {
                family: Option<String>,
                parameter_size: Option<String>,
                quantization_level: Option<String>,
            }

            let models: Vec<AiModelDescriptor> = serde_json::from_str::<TagsResp>(&body)
                .ok()
                .and_then(|r| r.models)
                .unwrap_or_default()
                .into_iter()
                .map(|m| AiModelDescriptor {
                    name: m.name,
                    size_bytes: m.size.unwrap_or(0),
                    family: m.details.as_ref().and_then(|d| d.family.clone()),
                    parameter_size: m.details.as_ref().and_then(|d| d.parameter_size.clone()),
                    quantization: m
                        .details
                        .as_ref()
                        .and_then(|d| d.quantization_level.clone()),
                    modified_at: m.modified_at,
                })
                .collect();

            let msg = format!(
                "Ollama{} connected locally at {} — {} installed model{} ready (zero auto-downloads).",
                version
                    .as_deref()
                    .map(|v| format!(" v{v}"))
                    .unwrap_or_default(),
                ep.display_url,
                models.len(),
                if models.len() == 1 { "" } else { "s" }
            );

            Ok(AiRuntimeStatus {
                provider: "ollama-local".to_string(),
                endpoint: ep.display_url,
                local_only_enforced: settings.privacy_security.local_only_operation,
                installed: true,
                binary_path,
                reachable: true,
                version,
                models,
                supported_capabilities,
                status_message: msg,
                checked_at: Utc::now(),
            })
        }
        _ => {
            let msg = if installed {
                format!(
                    "Ollama is installed locally, but the background server is not listening at {}. Start Ollama locally and click Refresh to connect.",
                    ep.display_url
                )
            } else {
                format!(
                    "No local Ollama runtime detected at {}. Antibits works offline without AI and never installs models automatically.",
                    ep.display_url
                )
            };

            Ok(AiRuntimeStatus {
                provider: "ollama-local".to_string(),
                endpoint: ep.display_url,
                local_only_enforced: settings.privacy_security.local_only_operation,
                installed,
                binary_path,
                reachable: false,
                version: None,
                models: Vec::new(),
                supported_capabilities,
                status_message: msg,
                checked_at: Utc::now(),
            })
        }
    }
}

/// Queries `/api/show` on local Ollama to fetch real model context window and capabilities.
pub fn fetch_model_details(
    settings: &AppSettings,
    model_name: &str,
) -> Result<AiModelDetails, AppErrorPayload> {
    let ep = parse_and_validate_endpoint(
        &settings.ai.local_endpoint,
        settings.privacy_security.local_only_operation,
    )?;
    let payload = serde_json::json!({ "model": model_name }).to_string();
    let (status, body) = http_json_request(&ep, "POST", "/api/show", Some(&payload), 5_000)?;
    if status != 200 {
        return Err(AppErrorPayload::new(
            "AI_MODEL_SHOW_FAILED",
            format!("Could not inspect local model '{model_name}'."),
            format!(
                "Ollama /api/show returned HTTP {status}: {}",
                body.chars().take(200).collect::<String>()
            ),
            "Verify the selected model is installed locally and Ollama is running.",
            true,
        ));
    }

    let val: serde_json::Value = serde_json::from_str(&body).map_err(|e| {
        AppErrorPayload::new(
            "AI_MODEL_SHOW_PARSE_FAILED",
            "Failed parsing Ollama model metadata.",
            e.to_string(),
            "Retry selecting the model.",
            true,
        )
    })?;

    let details = val.get("details");
    let family = details
        .and_then(|d| d.get("family"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let parameter_size = details
        .and_then(|d| d.get("parameter_size"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let quantization = details
        .and_then(|d| d.get("quantization_level"))
        .and_then(|v| v.as_str())
        .map(String::from);

    let context_length = val
        .get("model_info")
        .and_then(|m| m.as_object())
        .and_then(|obj| {
            obj.iter()
                .find(|(k, _)| k.ends_with(".context_length"))
                .and_then(|(_, v)| v.as_u64())
        })
        .map(|n| n as u32);

    let capabilities = val
        .get("capabilities")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Ok(AiModelDetails {
        name: model_name.to_string(),
        family,
        parameter_size,
        quantization,
        context_length,
        capabilities,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct OllamaChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct OllamaStreamOutcome {
    pub full_content: String,
    pub prompt_tokens: Option<u64>,
    pub eval_tokens: Option<u64>,
    pub total_duration_ms: Option<u64>,
    pub cancelled: bool,
}

/// Streams a chat completion from local Ollama `/api/chat` (`stream: true`),
/// checking cooperative `AtomicBool` cancellation continuously and capturing real
/// token & timing metrics without adding any external HTTP dependencies.
pub fn stream_ollama_chat<F>(
    settings: &AppSettings,
    model_name: &str,
    messages: &[OllamaChatMessage],
    cancel: &AtomicBool,
    mut on_delta: F,
) -> Result<OllamaStreamOutcome, AppErrorPayload>
where
    F: FnMut(&str),
{
    let ep = parse_and_validate_endpoint(
        &settings.ai.local_endpoint,
        settings.privacy_security.local_only_operation,
    )?;

    let body_json = serde_json::json!({
        "model": model_name,
        "messages": messages,
        "stream": true,
        "options": {
            "num_ctx": settings.ai.max_context_tokens.clamp(2048, 32768)
        }
    })
    .to_string();

    let mut stream = connect_endpoint(&ep, 5_000)?;
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));

    let req = format!(
        "POST /api/chat HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        ep.host,
        ep.port,
        body_json.len()
    );
    stream.write_all(req.as_bytes()).map_err(|e| {
        AppErrorPayload::new(
            "AI_CHAT_WRITE_FAILED",
            "Failed sending prompt to local Ollama runtime.",
            e.to_string(),
            "Verify Ollama is running locally and retry.",
            true,
        )
    })?;
    stream.write_all(body_json.as_bytes()).map_err(|e| {
        AppErrorPayload::new(
            "AI_CHAT_WRITE_FAILED",
            "Failed sending chat payload to local Ollama runtime.",
            e.to_string(),
            "Retry sending the prompt.",
            true,
        )
    })?;
    let _ = stream.flush();

    let mut reader = BufReader::new(stream);
    let started = Instant::now();
    let max_wait = Duration::from_secs(180);

    // 1. Read HTTP status & headers (polling for cooperative cancellation during model warm-up!)
    let mut header_lines = Vec::new();
    let mut line_buf = String::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(OllamaStreamOutcome {
                full_content: String::new(),
                prompt_tokens: None,
                eval_tokens: None,
                total_duration_ms: Some(started.elapsed().as_millis() as u64),
                cancelled: true,
            });
        }
        if started.elapsed() >= max_wait {
            return Err(AppErrorPayload::new(
                "AI_CHAT_TIMEOUT",
                "Timed out waiting for local Ollama model response.",
                "Exceeded 180s inference wait limit.",
                "Try a smaller installed model (e.g., qwen2.5:3b) or check GPU/RAM availability.",
                true,
            ));
        }

        line_buf.clear();
        match reader.read_line(&mut line_buf) {
            Ok(0) => break,
            Ok(_) => {
                if line_buf == "\r\n" || line_buf == "\n" {
                    break;
                }
                header_lines.push(line_buf.trim().to_string());
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(e) => {
                return Err(AppErrorPayload::new(
                    "AI_CHAT_READ_FAILED",
                    "Connection lost while waiting for Ollama response headers.",
                    e.to_string(),
                    "Verify Ollama is still running locally and retry.",
                    true,
                ));
            }
        }
    }

    let status_code = header_lines
        .first()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);
    let is_chunked = header_lines.iter().any(|h| {
        h.to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
    });

    if status_code != 200 {
        let mut err_body = String::new();
        let _ = reader.read_to_string(&mut err_body);
        return Err(AppErrorPayload::new(
            "AI_CHAT_HTTP_ERROR",
            format!("Local Ollama returned HTTP {status_code} for model '{model_name}'."),
            err_body.chars().take(400).collect::<String>(),
            "Verify the selected model is installed in Ollama (Antibits never auto-downloads models).",
            true,
        ));
    }

    // 2. Stream NDJSON lines (handling HTTP/1.1 chunked framing transparently!)
    let mut full_content = String::new();
    let mut prompt_tokens = None;
    let mut eval_tokens = None;
    let mut total_duration_ms = None;
    let mut cancelled = false;
    let mut ndjson_buf = String::new();

    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        if started.elapsed() >= max_wait {
            return Err(AppErrorPayload::new(
                "AI_CHAT_TIMEOUT",
                "Local AI generation timed out before completing.",
                "Exceeded 180s stream limit.",
                "Use a faster local model or shorten attached context.",
                true,
            ));
        }

        let chunk_text = if is_chunked {
            match read_next_http_chunk(&mut reader, cancel)? {
                ChunkRead::Cancelled => {
                    cancelled = true;
                    break;
                }
                ChunkRead::Eof => break,
                ChunkRead::Data(s) => s,
            }
        } else {
            line_buf.clear();
            match reader.read_line(&mut line_buf) {
                Ok(0) => break,
                Ok(_) => line_buf.clone(),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(_) => break,
            }
        };

        ndjson_buf.push_str(&chunk_text);

        while let Some(nl) = ndjson_buf.find('\n') {
            let json_line = ndjson_buf[..nl].trim().to_string();
            ndjson_buf.drain(..=nl);
            if json_line.is_empty() {
                continue;
            }
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json_line) {
                if let Some(delta) = parsed
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_str())
                {
                    if !delta.is_empty() {
                        full_content.push_str(delta);
                        on_delta(delta);
                    }
                }
                if parsed
                    .get("done")
                    .and_then(|d| d.as_bool())
                    .unwrap_or(false)
                {
                    prompt_tokens = parsed.get("prompt_eval_count").and_then(|v| v.as_u64());
                    eval_tokens = parsed.get("eval_count").and_then(|v| v.as_u64());
                    total_duration_ms = parsed
                        .get("total_duration")
                        .and_then(|v| v.as_u64())
                        .map(|ns| ns / 1_000_000)
                        .or_else(|| Some(started.elapsed().as_millis() as u64));
                }
            }
        }
    }

    if total_duration_ms.is_none() {
        total_duration_ms = Some(started.elapsed().as_millis() as u64);
    }

    Ok(OllamaStreamOutcome {
        full_content,
        prompt_tokens,
        eval_tokens,
        total_duration_ms,
        cancelled,
    })
}

enum ChunkRead {
    Data(String),
    Eof,
    Cancelled,
}

fn read_next_http_chunk<R: BufRead>(
    reader: &mut R,
    cancel: &AtomicBool,
) -> Result<ChunkRead, AppErrorPayload> {
    let mut size_line = String::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(ChunkRead::Cancelled);
        }
        size_line.clear();
        match reader.read_line(&mut size_line) {
            Ok(0) => return Ok(ChunkRead::Eof),
            Ok(_) => {
                let trimmed = size_line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let hex = trimmed.split(';').next().unwrap_or(trimmed).trim();
                let chunk_len = usize::from_str_radix(hex, 16).unwrap_or(0);
                if chunk_len == 0 {
                    return Ok(ChunkRead::Eof);
                }
                let mut buf = vec![0u8; chunk_len];
                let mut read_so_far = 0usize;
                while read_so_far < chunk_len {
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(ChunkRead::Cancelled);
                    }
                    match reader.read(&mut buf[read_so_far..]) {
                        Ok(0) => break,
                        Ok(n) => read_so_far += n,
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue;
                        }
                        Err(e) => {
                            return Err(AppErrorPayload::new(
                                "AI_STREAM_READ_FAILED",
                                "Interrupted while reading local Ollama stream.",
                                e.to_string(),
                                "Retry sending the message.",
                                true,
                            ));
                        }
                    }
                }
                // Consume trailing CRLF
                let mut crlf = [0u8; 2];
                let _ = reader.read_exact(&mut crlf);
                return Ok(ChunkRead::Data(
                    String::from_utf8_lossy(&buf[..read_so_far]).to_string(),
                ));
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(e) => {
                return Err(AppErrorPayload::new(
                    "AI_STREAM_HEADER_FAILED",
                    "Failed reading chunk size from local Ollama stream.",
                    e.to_string(),
                    "Verify Ollama is running and retry.",
                    true,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_loopback_when_local_only_enabled() {
        let ok = parse_and_validate_endpoint("http://127.0.0.1:11434", true).unwrap();
        assert_eq!(ok.host, "127.0.0.1");
        assert_eq!(ok.port, 11434);

        let ok2 = parse_and_validate_endpoint("http://localhost:11434", true).unwrap();
        assert_eq!(ok2.host, "127.0.0.1");

        let blocked = parse_and_validate_endpoint("http://192.168.1.50:11434", true).unwrap_err();
        assert_eq!(blocked.code, "AI_LOCAL_ONLY_VIOLATION");

        let https_err = parse_and_validate_endpoint("https://api.openai.com/v1", true).unwrap_err();
        assert_eq!(https_err.code, "AI_ENDPOINT_SCHEME_UNSUPPORTED");
    }

    #[test]
    fn decodes_http_chunked_stream_frames() {
        let frame = b"1b\r\n{\"message\":{\"content\":\"hi\"}}\r\n0\r\n\r\n";
        let mut cursor = BufReader::new(&frame[..]);
        let cancel = AtomicBool::new(false);
        match read_next_http_chunk(&mut cursor, &cancel).unwrap() {
            ChunkRead::Data(s) => assert_eq!(s, "{\"message\":{\"content\":\"hi\"}"),
            _ => panic!("Expected Data chunk"),
        }
    }
}
