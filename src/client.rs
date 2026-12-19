use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{Client, Method, Response, StatusCode, multipart};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tracing::{debug, warn};

use crate::error::{DiscordError, hint_for_discord_error};

const EMOJI_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC.remove(b'_').remove(b'-');

pub const DEFAULT_DISCORD_API_BASE: &str = "https://discord.com/api/v10";
pub const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;
const FOURTEEN_DAYS_MS: u64 = 14 * 24 * 60 * 60 * 1000;
const MAX_RATE_LIMIT_RETRIES: usize = 3;
const MAX_RETRY_SLEEP_SECS: f64 = 15.0;

#[derive(Debug, Clone)]
struct BucketState {
    remaining: u32,
    reset_at: Instant,
}

#[derive(Debug, Default)]
struct RateLimitTracker {
    global_reset_at: Option<Instant>,
    route_to_bucket: HashMap<String, String>,
    buckets: HashMap<String, BucketState>,
}

/// Async Discord Bot REST API v10 client with automatic rate-limit handling,
/// `X-Audit-Log-Reason` header encoding, and enriched error diagnostics.
#[derive(Clone)]
pub struct DiscordClient {
    http: Client,
    token: Arc<String>,
    base_url: Arc<String>,
    rate_limits: Arc<Mutex<RateLimitTracker>>,
}

impl DiscordClient {
    pub fn new(token: impl Into<String>) -> Result<Self, DiscordError> {
        Self::with_base_url(token, DEFAULT_DISCORD_API_BASE)
    }

    pub fn with_base_url(
        token: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Result<Self, DiscordError> {
        let raw_token = token.into();
        let trimmed = raw_token.trim();
        if trimmed.is_empty() {
            return Err(DiscordError::Config(
                "DISCORD_BOT_TOKEN is empty. Set DISCORD_BOT_TOKEN in your environment or .env file.".into(),
            ));
        }
        // Strip accidental "Bot " prefix if user included it
        let clean_token = trimmed
            .strip_prefix("Bot ")
            .unwrap_or(trimmed)
            .trim()
            .to_string();

        let http = Client::builder()
            .user_agent(concat!(
                "DiscordBot (https://github.com/discord-mcp/discord-mcp, ",
                env!("CARGO_PKG_VERSION"),
                ")"
            ))
            .timeout(Duration::from_secs(30))
            .build()?;

        Ok(Self {
            http,
            token: Arc::new(clean_token),
            base_url: Arc::new(base_url.into().trim_end_matches('/').to_string()),
            rate_limits: Arc::new(Mutex::new(RateLimitTracker::default())),
        })
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Validates that a Discord Snowflake ID is a non-empty base-10 64-bit unsigned integer.
    pub fn validate_snowflake(id: &str, field_name: &str) -> Result<u64, DiscordError> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return Err(DiscordError::Validation(format!(
                "{field_name} cannot be empty; expected a numeric Discord snowflake ID."
            )));
        }
        trimmed.parse::<u64>().map_err(|_| {
            DiscordError::Validation(format!(
                "Invalid {field_name} '{trimmed}': expected a numeric Discord snowflake ID (e.g. '123456789012345678')."
            ))
        })
    }

    /// Returns the Unix timestamp in milliseconds encoded inside a Discord Snowflake.
    pub fn snowflake_timestamp_ms(snowflake: u64) -> u64 {
        (snowflake >> 22) + DISCORD_EPOCH_MS
    }

    /// Checks whether a Discord message Snowflake is younger than 14 days (required for bulk delete).
    pub fn is_within_14_days(snowflake: u64) -> bool {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let msg_ms = Self::snowflake_timestamp_ms(snowflake);
        // Subtract a small 60s safety margin to avoid boundary races with Discord's clock
        now_ms.saturating_sub(msg_ms) < FOURTEEN_DAYS_MS.saturating_sub(60_000)
    }

    /// Percent-encodes an emoji string (Unicode emoji or `name:id`) for reaction endpoints.
    pub fn encode_emoji(emoji: &str) -> Result<String, DiscordError> {
        let trimmed = emoji.trim();
        if trimmed.is_empty() {
            return Err(DiscordError::Validation(
                "emoji cannot be empty; supply a Unicode emoji (e.g. '👍') or custom emoji 'name:id'.".into(),
            ));
        }
        // Strip optional <:name:id> or <a:name:id> wrapper if an AI agent passes raw Discord markup
        let normalized = trimmed
            .strip_prefix("<a:")
            .or_else(|| trimmed.strip_prefix("<:"))
            .and_then(|s| s.strip_suffix('>'))
            .unwrap_or(trimmed);

        // Preserve ':' for custom emoji `name:id`, percent-encode everything else non-alphanumeric (keeping '_' and '-')
        let encoded = normalized
            .split(':')
            .map(|part| utf8_percent_encode(part, EMOJI_ENCODE_SET).to_string())
            .collect::<Vec<_>>()
            .join(":");
        Ok(encoded)
    }

    fn encode_audit_reason(reason: &str) -> String {
        utf8_percent_encode(reason.trim(), NON_ALPHANUMERIC).to_string()
    }

    /// Computes a stable route key for per-bucket rate-limit tracking.
    fn route_key(method: &Method, path: &str) -> String {
        let clean_path = path.split('?').next().unwrap_or(path);
        format!("{method} {clean_path}")
    }

    async fn wait_for_rate_limit(&self, route_key: &str) {
        let sleep_dur = {
            let tracker = self.rate_limits.lock().await;
            let now = Instant::now();
            let mut wait: Option<Duration> = None;

            if let Some(global_reset) = tracker.global_reset_at {
                if global_reset > now {
                    wait = Some(global_reset - now);
                }
            }
            if let Some(bucket_id) = tracker.route_to_bucket.get(route_key) {
                if let Some(state) = tracker.buckets.get(bucket_id) {
                    if state.remaining == 0 && state.reset_at > now {
                        let bucket_wait = state.reset_at - now;
                        wait = Some(wait.map_or(bucket_wait, |w| w.max(bucket_wait)));
                    }
                }
            }
            wait
        };

        if let Some(dur) = sleep_dur {
            let bounded = dur.min(Duration::from_secs_f64(MAX_RETRY_SLEEP_SECS));
            debug!(route = route_key, wait_ms = bounded.as_millis(), "Pausing for Discord rate-limit bucket");
            tokio::time::sleep(bounded).await;
        }
    }

    async fn record_rate_limit_headers(&self, route_key: &str, response: &Response) {
        let headers = response.headers();
        let bucket = headers
            .get("x-ratelimit-bucket")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);
        let remaining = headers
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u32>().ok());
        let reset_after = headers
            .get("x-ratelimit-reset-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<f64>().ok());

        if let (Some(bucket_id), Some(rem), Some(after_secs)) = (bucket, remaining, reset_after) {
            let mut tracker = self.rate_limits.lock().await;
            tracker
                .route_to_bucket
                .insert(route_key.to_string(), bucket_id.clone());
            tracker.buckets.insert(
                bucket_id,
                BucketState {
                    remaining: rem,
                    reset_at: Instant::now() + Duration::from_secs_f64(after_secs.max(0.0)),
                },
            );
        }
    }

    pub async fn request(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(String, String)]>,
        body: Option<&Value>,
        audit_reason: Option<&str>,
    ) -> Result<Value, DiscordError> {
        self.request_inner(method, path, query, body, audit_reason, true)
            .await
    }

    /// Sends a request without Bot Authorization header (e.g., executing a webhook with its token).
    pub async fn request_unauthenticated(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(String, String)]>,
        body: Option<&Value>,
    ) -> Result<Value, DiscordError> {
        self.request_inner(method, path, query, body, None, false)
            .await
    }

    async fn request_inner(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(String, String)]>,
        body: Option<&Value>,
        audit_reason: Option<&str>,
        with_bot_auth: bool,
    ) -> Result<Value, DiscordError> {
        let route_key = Self::route_key(&method, path);
        let url = format!("{}{}", self.base_url, path);

        for attempt in 0..=MAX_RATE_LIMIT_RETRIES {
            self.wait_for_rate_limit(&route_key).await;

            let mut req = self.http.request(method.clone(), &url);
            if with_bot_auth {
                req = req.header("Authorization", format!("Bot {}", self.token));
            }
            if let Some(q) = query {
                if !q.is_empty() {
                    req = req.query(q);
                }
            }
            if let Some(reason) = audit_reason {
                if !reason.trim().is_empty() {
                    req = req.header("X-Audit-Log-Reason", Self::encode_audit_reason(reason));
                }
            }
            if let Some(json_body) = body {
                req = req.json(json_body);
            }

            let resp = req.send().await?;
            self.record_rate_limit_headers(&route_key, &resp).await;

            if resp.status() == StatusCode::TOO_MANY_REQUESTS {
                let header_retry = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<f64>().ok());
                let body_json = resp.json::<Value>().await.ok();
                let retry_after = body_json
                    .as_ref()
                    .and_then(|v| v.get("retry_after"))
                    .and_then(|v| v.as_f64())
                    .or(header_retry)
                    .unwrap_or(1.0);
                let global = body_json
                    .as_ref()
                    .and_then(|v| v.get("global"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                if global {
                    let mut tracker = self.rate_limits.lock().await;
                    tracker.global_reset_at =
                        Some(Instant::now() + Duration::from_secs_f64(retry_after.max(0.1)));
                }

                if attempt < MAX_RATE_LIMIT_RETRIES && retry_after <= MAX_RETRY_SLEEP_SECS {
                    warn!(
                        route = route_key,
                        retry_after,
                        global,
                        attempt,
                        "Hit Discord 429 rate limit; backing off before retry"
                    );
                    tokio::time::sleep(Duration::from_secs_f64(retry_after.max(0.05))).await;
                    continue;
                }

                return Err(DiscordError::RateLimited {
                    retry_after_secs: retry_after,
                    global,
                });
            }

            return Self::parse_response(resp).await;
        }

        Err(DiscordError::RateLimited {
            retry_after_secs: 1.0,
            global: false,
        })
    }

    /// Sends a multipart/form-data POST request (used for creating guild stickers).
    pub async fn post_multipart(
        &self,
        path: &str,
        form: multipart::Form,
        audit_reason: Option<&str>,
    ) -> Result<Value, DiscordError> {
        self.request_multipart(Method::POST, path, None, form, audit_reason, true)
            .await
    }

    /// Sends a multipart/form-data request with full method, query, auth, and rate-limit support
    /// (used for uploading file attachments in messages, edits, webhooks, and forum posts).
    pub async fn request_multipart(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(String, String)]>,
        form: multipart::Form,
        audit_reason: Option<&str>,
        with_bot_auth: bool,
    ) -> Result<Value, DiscordError> {
        let route_key = Self::route_key(&method, path);
        self.wait_for_rate_limit(&route_key).await;

        let url = format!("{}{}", self.base_url, path);
        let mut req = self.http.request(method, &url).multipart(form);
        if with_bot_auth {
            req = req.header("Authorization", format!("Bot {}", self.token));
        }
        if let Some(q) = query {
            if !q.is_empty() {
                req = req.query(q);
            }
        }
        if let Some(reason) = audit_reason {
            if !reason.trim().is_empty() {
                req = req.header("X-Audit-Log-Reason", Self::encode_audit_reason(reason));
            }
        }

        let resp = req.send().await?;
        self.record_rate_limit_headers(&route_key, &resp).await;
        Self::parse_response(resp).await
    }

    async fn parse_response(resp: Response) -> Result<Value, DiscordError> {
        let status = resp.status();
        if status == StatusCode::NO_CONTENT {
            return Ok(json!({ "ok": true, "status": 204 }));
        }

        let text = resp.text().await?;
        if status.is_success() {
            if text.trim().is_empty() {
                return Ok(json!({ "ok": true, "status": status.as_u16() }));
            }
            return Ok(serde_json::from_str(&text)
                .unwrap_or_else(|_| json!({ "ok": true, "raw": text })));
        }

        let parsed: Option<Value> = serde_json::from_str(&text).ok();
        let code = parsed
            .as_ref()
            .and_then(|v| v.get("code"))
            .and_then(|v| v.as_u64());
        let message = parsed
            .as_ref()
            .and_then(|v| v.get("message"))
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                if text.trim().is_empty() {
                    status
                        .canonical_reason()
                        .unwrap_or("Unknown HTTP error")
                        .to_string()
                } else {
                    text.clone()
                }
            });
        let details = parsed.as_ref().and_then(|v| v.get("errors")).cloned();
        let hint = hint_for_discord_error(status.as_u16(), code);

        Err(DiscordError::Api {
            status: status.as_u16(),
            code,
            message,
            details,
            hint,
        })
    }

    // Convenience HTTP helpers
    pub async fn get(
        &self,
        path: &str,
        query: Option<&[(String, String)]>,
    ) -> Result<Value, DiscordError> {
        self.request(Method::GET, path, query, None, None).await
    }

    pub async fn post(
        &self,
        path: &str,
        body: Option<&Value>,
        audit_reason: Option<&str>,
    ) -> Result<Value, DiscordError> {
        self.request(Method::POST, path, None, body, audit_reason)
            .await
    }

    pub async fn patch(
        &self,
        path: &str,
        body: &Value,
        audit_reason: Option<&str>,
    ) -> Result<Value, DiscordError> {
        self.request(Method::PATCH, path, None, Some(body), audit_reason)
            .await
    }

    pub async fn put(
        &self,
        path: &str,
        body: Option<&Value>,
        audit_reason: Option<&str>,
    ) -> Result<Value, DiscordError> {
        self.request(Method::PUT, path, None, body, audit_reason)
            .await
    }

    pub async fn delete(
        &self,
        path: &str,
        audit_reason: Option<&str>,
    ) -> Result<Value, DiscordError> {
        self.request(Method::DELETE, path, None, None, audit_reason)
            .await
    }
}

/// Helper to format a JSON result cleanly for MCP tool text output.
pub fn format_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_snowflakes() {
        assert_eq!(
            DiscordClient::validate_snowflake("175928847299117063", "channel_id").unwrap(),
            175928847299117063
        );
        assert!(DiscordClient::validate_snowflake("abc", "channel_id").is_err());
        assert!(DiscordClient::validate_snowflake("", "channel_id").is_err());
    }

    #[test]
    fn encodes_unicode_and_custom_emoji() {
        assert_eq!(DiscordClient::encode_emoji("👍").unwrap(), "%F0%9F%91%8D");
        assert_eq!(
            DiscordClient::encode_emoji("<:pepe:123456789>").unwrap(),
            "pepe:123456789"
        );
        assert_eq!(
            DiscordClient::encode_emoji("<a:party_blob:987654321>").unwrap(),
            "party_blob:987654321"
        );
    }

    #[test]
    fn detects_old_snowflake_for_bulk_delete() {
        // 2016 Discord snowflake
        assert!(!DiscordClient::is_within_14_days(175928847299117063));
        // Synthetic snowflake from "now"
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let recent_sf = (now_ms - DISCORD_EPOCH_MS) << 22;
        assert!(DiscordClient::is_within_14_days(recent_sf));
    }
}
