use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};

/// Detection counters returned by VirusTotal.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Verdict {
    pub malicious: u64,
    pub suspicious: u64,
    pub harmless: u64,
    pub undetected: u64,
    pub timeout: u64,
    pub confirmed_timeout: u64,
    pub failure: u64,
    pub type_unsupported: u64,
}

/// One entry in the local scan history.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScanEntry {
    pub hash: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub created_at: u64,
    #[serde(default)]
    pub verdict: Option<Verdict>,
}

impl ScanEntry {
    pub fn from_parts(name: String, path: String, size: u64, hash: String) -> Self {
        Self {
            hash,
            name,
            path,
            size,
            created_at: now_secs(),
            verdict: None,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct FileReport {
    pub data: Option<ReportData>,
    pub error: Option<ApiErrorBody>,
    /// Original JSON, kept for the "View raw report" window.
    #[serde(skip)]
    pub raw: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ReportData {
    #[serde(deserialize_with = "null_as_empty")]
    pub id: String,
    pub attributes: ReportAttributes,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ReportAttributes {
    #[allow(dead_code)]
    #[serde(default, deserialize_with = "null_vec")]
    pub names: Vec<String>,
    pub last_analysis_stats: Verdict,
    #[serde(default)]
    pub last_analysis_results: BTreeMap<String, AnalysisResult>,
    #[serde(deserialize_with = "null_as_empty")]
    pub type_description: String,
    #[serde(deserialize_with = "null_as_empty")]
    pub type_extension: String,
    #[serde(deserialize_with = "null_as_empty")]
    pub sha256: String,
    pub times_submitted: u64,
    pub last_analysis_date: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ApiErrorBody {
    #[serde(deserialize_with = "null_as_empty")]
    pub message: String,
}

/// A single antivirus engine's verdict.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct AnalysisResult {
    #[serde(deserialize_with = "null_as_empty")]
    pub engine_name: String,
    #[serde(deserialize_with = "null_as_empty")]
    pub engine_version: String,
    #[serde(deserialize_with = "null_as_empty")]
    pub category: String,
    #[serde(deserialize_with = "null_as_empty")]
    pub result: String,
}

/// VirusTotal returns `null` for several optional string fields.
fn null_as_empty<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn null_vec<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<Vec<Option<String>>>::deserialize(deserializer)?
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect())
}

#[derive(Debug, Deserialize)]
struct UploadResponse {
    data: UploadData,
}

#[derive(Debug, Deserialize)]
struct UploadData {
    id: String,
}

#[derive(Debug, Deserialize)]
struct UploadUrlResponse {
    data: String,
}

pub fn parse_upload_id(body: &str) -> anyhow::Result<String> {
    let value: UploadResponse = serde_json::from_str(body)?;
    Ok(value.data.id)
}

pub fn parse_upload_url(body: &str) -> anyhow::Result<String> {
    let value: UploadUrlResponse = serde_json::from_str(body)?;
    Ok(value.data)
}

pub fn parse_api_error(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    value["error"]["message"]
        .as_str()
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Minimal UTC date formatter (no extra dependency).
pub fn format_date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        year,
        month,
        day,
        rem / 3600,
        (rem % 3600) / 60
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    y += if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

pub fn relative_date(secs: u64) -> String {
    let now = now_secs();
    if secs == 0 {
        return "unknown date".to_owned();
    }
    let days = now.saturating_sub(secs) / 86_400;
    let date = format_date(secs);
    match days {
        0 => format!("{date} (today)"),
        1 => format!("{date} (1 day ago)"),
        d => format!("{date} ({d} days ago)"),
    }
}

