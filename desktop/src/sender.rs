use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PingResponse {
    pub app: String,
    pub version: u32,
    pub name: String,
    pub device_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UploadResult {
    pub ok: bool,
    pub bytes: u64,
    pub error: Option<String>,
}

pub fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    }
}

pub fn ping_device(host: &str, port: u16) -> Result<PingResponse, String> {
    if host.trim().is_empty() {
        return Err("Device IP is not configured".to_string());
    }
    let url = format!("http://{}:{}/api/v1/ping", host.trim(), port);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout_read(Duration::from_secs(3))
        .build();

    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Cannot reach device: {e}"))?;

    resp.into_json::<PingResponse>()
        .map_err(|e| format!("Invalid ping response: {e}"))
}

pub fn upload_file(path: &Path, host: &str, port: u16, pin: &str) -> UploadResult {
    if host.trim().is_empty() {
        return UploadResult {
            ok: false,
            bytes: 0,
            error: Some("Device IP is not configured".to_string()),
        };
    }

    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("clip.bin");
    let encoded_name = urlencoding::encode(filename);

    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            return UploadResult {
                ok: false,
                bytes: 0,
                error: Some(format!("Open failed: {e}")),
            }
        }
    };

    let len = match file.metadata() {
        Ok(m) => m.len(),
        Err(e) => {
            return UploadResult {
                ok: false,
                bytes: 0,
                error: Some(format!("Metadata failed: {e}")),
            }
        }
    };

    let url = format!("http://{}:{}/api/v1/upload", host.trim(), port);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_write(Duration::from_secs(300))
        .timeout_read(Duration::from_secs(30))
        .build();

    let result = agent
        .post(&url)
        .set("X-ClipDrop-Pin", pin.trim())
        .set("X-ClipDrop-Filename", &encoded_name)
        .set("Content-Type", mime_for_path(path))
        .set("Content-Length", &len.to_string())
        .send(file);

    match result {
        Ok(resp) if (200..300).contains(&resp.status()) => UploadResult {
            ok: true,
            bytes: len,
            error: None,
        },
        Ok(resp) => {
            let status = resp.status();
            let body = resp.into_string().unwrap_or_default();
            UploadResult {
                ok: false,
                bytes: 0,
                error: Some(format!("HTTP {status}: {body}")),
            }
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            let hint = if code == 401 {
                "Invalid PIN"
            } else {
                body.as_str()
            };
            UploadResult {
                ok: false,
                bytes: 0,
                error: Some(format!("HTTP {code}: {hint}")),
            }
        }
        Err(e) => UploadResult {
            ok: false,
            bytes: 0,
            error: Some(format!("Network error: {e}")),
        },
    }
}
