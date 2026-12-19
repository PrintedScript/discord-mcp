pub mod admin_apps;
pub mod automod;
pub mod bot;
pub mod channels;
pub mod events_voice;
pub mod expressions;
pub mod gateway;
pub mod guides;
pub mod guilds;
pub mod interactions;
pub mod invites_webhooks;
pub mod members;
pub mod messages;
pub mod roles;
pub mod threads;

use base64::Engine;
use reqwest::multipart;
use rmcp::ErrorData;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::client::format_json;
use crate::error::DiscordError;

pub fn ok_json(value: &Value) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::success(vec![ContentBlock::text(
        format_json(value),
    )]))
}

pub fn err_result(err: DiscordError) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::error(vec![ContentBlock::text(
        err.to_agent_message(),
    )]))
}

pub fn to_tool_result(res: Result<Value, DiscordError>) -> Result<CallToolResult, ErrorData> {
    match res {
        Ok(val) => ok_json(&val),
        Err(err) => err_result(err),
    }
}

/// Helper to insert an optional value into a JSON object map only when `Some`.
pub fn insert_opt<T: serde::Serialize>(
    map: &mut serde_json::Map<String, Value>,
    key: &str,
    val: Option<T>,
) {
    if let Some(v) = val {
        if let Ok(jv) = serde_json::to_value(v) {
            map.insert(key.to_string(), jv);
        }
    }
}

/// File attachment input for Discord multipart/form-data endpoints (`send_message`,
/// `edit_message`, `execute_webhook`, `start_thread_without_message`).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct FileAttachmentInput {
    #[schemars(description = "Filename displayed in Discord (e.g. 'report.md', 'chart.png'). Reference inside embeds or Components v2 as 'attachment://<filename>'.")]
    pub filename: String,
    #[schemars(description = "Local filesystem path to read file bytes from. Supply exactly one of file_path, content_base64, or content_text.")]
    pub file_path: Option<String>,
    #[schemars(description = "Base64-encoded file bytes (raw base64 or data URI). Supply exactly one of file_path, content_base64, or content_text.")]
    pub content_base64: Option<String>,
    #[schemars(description = "Plain UTF-8 text content for text/markdown/JSON/CSV/source files. Supply exactly one of file_path, content_base64, or content_text.")]
    pub content_text: Option<String>,
    #[schemars(description = "Optional MIME type (e.g. 'image/png', 'text/markdown', 'application/pdf'). Auto-inferred from filename extension if omitted.")]
    pub content_type: Option<String>,
    #[schemars(description = "Optional alt-text description for accessibility (up to 1024 characters).")]
    pub description: Option<String>,
    #[schemars(description = "If true, prefixes filename with 'SPOILER_' so Discord hides the file behind a spoiler click.")]
    pub spoiler: Option<bool>,
}

/// Infers a reasonable MIME content type from a filename extension.
pub fn infer_mime_type(filename: &str) -> &'static str {
    let ext = filename
        .rsplit('.')
        .next()
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "md" | "markdown" => "text/markdown",
        "txt" | "log" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

/// Builds a Discord-compliant `multipart/form-data` form containing `payload_json` and
/// indexed `files[0]`, `files[1]`, ... parts, appending attachment metadata entries to
/// `payload["attachments"]` (when `attachments_nested_key` is `None`),
/// `payload["message"]["attachments"]` (for Forum/Media posts), or
/// `payload["data"]["attachments"]` (for Interaction callbacks).
pub async fn build_discord_multipart(
    mut payload: Map<String, Value>,
    files: Vec<FileAttachmentInput>,
    attachments_nested_key: Option<&str>,
) -> Result<multipart::Form, DiscordError> {
    if files.is_empty() {
        return Err(DiscordError::Validation(
            "files array cannot be empty when building multipart payload.".into(),
        ));
    }
    if files.len() > 10 {
        return Err(DiscordError::Validation(format!(
            "Discord allows at most 10 file attachments per message (received {}).",
            files.len()
        )));
    }

    let mut new_attachment_meta: Vec<Value> = Vec::with_capacity(files.len());
    let mut parts: Vec<(String, multipart::Part)> = Vec::with_capacity(files.len());

    for (idx, file) in files.into_iter().enumerate() {
        let trimmed_name = file.filename.trim();
        if trimmed_name.is_empty() || trimmed_name.contains('/') || trimmed_name.contains('\\') {
            return Err(DiscordError::Validation(format!(
                "Invalid attachment filename '{}': must be a non-empty basename without path separators.",
                file.filename
            )));
        }

        let final_filename =
            if file.spoiler.unwrap_or(false) && !trimmed_name.starts_with("SPOILER_") {
                format!("SPOILER_{trimmed_name}")
            } else {
                trimmed_name.to_string()
            };

        let source_count = usize::from(file.file_path.is_some())
            + usize::from(file.content_base64.is_some())
            + usize::from(file.content_text.is_some());
        if source_count != 1 {
            return Err(DiscordError::Validation(format!(
                "Attachment '{final_filename}' must provide exactly ONE of file_path, content_base64, or content_text."
            )));
        }

        let bytes: Vec<u8> = if let Some(path) = file.file_path {
            tokio::fs::read(&path).await.map_err(|e| {
                DiscordError::Validation(format!(
                    "Failed to read file_path '{path}' for attachment '{final_filename}': {e}"
                ))
            })?
        } else if let Some(b64) = file.content_base64 {
            let raw_b64 = b64.split_once(',').map(|(_, d)| d).unwrap_or(&b64);
            base64::engine::general_purpose::STANDARD
                .decode(raw_b64.trim())
                .map_err(|e| {
                    DiscordError::Validation(format!(
                        "Invalid content_base64 for attachment '{final_filename}': {e}"
                    ))
                })?
        } else if let Some(txt) = file.content_text {
            txt.into_bytes()
        } else {
            unreachable!()
        };

        let mime = file
            .content_type
            .as_deref()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| infer_mime_type(&final_filename));

        let part = multipart::Part::bytes(bytes)
            .file_name(final_filename.clone())
            .mime_str(mime)
            .map_err(|e| {
                DiscordError::Validation(format!(
                    "Invalid content_type '{mime}' for attachment '{final_filename}': {e}"
                ))
            })?;

        let mut meta = Map::new();
        meta.insert("id".into(), json!(idx));
        meta.insert("filename".into(), Value::String(final_filename));
        if let Some(desc) = file.description {
            meta.insert("description".into(), Value::String(desc));
        }
        new_attachment_meta.push(Value::Object(meta));
        parts.push((format!("files[{idx}]"), part));
    }

    if let Some(nested_key) = attachments_nested_key {
        let nested_val = payload
            .entry(nested_key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(nested_obj) = nested_val.as_object_mut() {
            let existing = nested_obj
                .entry("attachments".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Some(arr) = existing.as_array_mut() {
                arr.extend(new_attachment_meta);
            }
        }
    } else {
        let existing = payload
            .entry("attachments".to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(arr) = existing.as_array_mut() {
            arr.extend(new_attachment_meta);
        }
    }

    let payload_str = serde_json::to_string(&Value::Object(payload))
        .map_err(|e| DiscordError::Validation(format!("Failed to serialize payload_json: {e}")))?;

    let payload_part = multipart::Part::text(payload_str)
        .mime_str("application/json")
        .map_err(|e| DiscordError::Validation(format!("Failed to build payload_json part: {e}")))?;

    let mut form = multipart::Form::new().part("payload_json", payload_part);
    for (field_name, part) in parts {
        form = form.part(field_name, part);
    }
    Ok(form)
}
