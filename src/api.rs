use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::blocking::{Client, multipart::Form};

use crate::models::{FileReport, parse_api_error, parse_upload_id, parse_upload_url};

const API_BASE: &str = "https://www.virustotal.com/api/v3";
const LARGE_FILE_THRESHOLD: u64 = 32 * 1024 * 1024;

fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent("VirusTotal-Desktop-RS/1.0")
        .timeout(Duration::from_secs(300))
        .build()?)
}

fn describe(status: reqwest::StatusCode, body: &str) -> String {
    if let Some(message) = parse_api_error(body) {
        format!("{status} — {message}")
    } else {
        format!("HTTP {status}")
    }
}

/// Upload a file for analysis and return its VirusTotal identifier (SHA-256).
pub fn scan_file(api_key: &str, path: &Path) -> Result<String> {
    let http = client()?;
    let size = std::fs::metadata(path).context("Cannot read the selected file")?.len();

    let (url, large) = if size > LARGE_FILE_THRESHOLD {
        let response = http
            .get(format!("{API_BASE}/files/upload_url"))
            .header("accept", "application/json")
            .header("x-apikey", api_key)
            .send()
            .context("Could not request a large-file upload URL")?;
        let status = response.status();
        let body = response.text().unwrap_or_default();
        if !status.is_success() {
            bail!("{}", describe(status, &body));
        }
        (parse_upload_url(&body).context("Invalid upload URL response")?, true)
    } else {
        (format!("{API_BASE}/files"), false)
    };

    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    let part = reqwest::blocking::multipart::Part::file(path)
        .context("Cannot open the file for upload")?
        .file_name(name)
        .mime_str("application/octet-stream")?;
    let form = Form::new().part("file", part);

    let mut request = http
        .post(&url)
        .header("accept", "application/json")
        .header("x-apikey", api_key)
        .multipart(form);
    if large {
        // Large-file uploads go to a one-off URL supplied by the API.
        request = request.header("x-apikey", api_key);
    }

    let response = request.send().context("Upload request failed")?;
    let status = response.status();
    let body = response.text().unwrap_or_default();
    if !status.is_success() {
        bail!("{}", describe(status, &body));
    }
    parse_upload_id(&body).context("Unexpected upload response")
}

/// Fetch the analysis report for a file hash.
pub fn get_report(api_key: &str, hash: &str) -> Result<FileReport> {
    let http = client()?;
    let response = http
        .get(format!("{API_BASE}/files/{hash}"))
        .header("accept", "application/json")
        .header("x-apikey", api_key)
        .send()
        .context("Report request failed")?;
    let status = response.status();
    let body = response.text().unwrap_or_default();
    if !status.is_success() {
        bail!("{}", describe(status, &body));
    }
    let mut report: FileReport = serde_json::from_str(&body).context("Invalid report response")?;
    report.raw = serde_json::to_string_pretty(&serde_json::from_str::<serde_json::Value>(&body)?)
        .unwrap_or_else(|_| body.clone());
    Ok(report)
}

/// Ask VirusTotal to re-analyse an already uploaded file.
pub fn request_reanalysis(api_key: &str, hash: &str) -> Result<()> {
    let http = client()?;
    let response = http
        .post(format!("{API_BASE}/files/{hash}/analyse"))
        .header("accept", "application/json")
        .header("x-apikey", api_key)
        .send()
        .context("Reanalysis request failed")?;
    let status = response.status();
    let body = response.text().unwrap_or_default();
    if status.is_success() {
        Ok(())
    } else {
        bail!("{}", describe(status, &body))
    }
}
