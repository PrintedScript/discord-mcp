use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DiscordError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Discord rate limit exceeded (global={global}, retry_after={retry_after_secs:.2}s)")]
    RateLimited { retry_after_secs: f64, global: bool },

    #[error("Discord API error (HTTP {status}, code={code:?}): {message}")]
    Api {
        status: u16,
        code: Option<u64>,
        message: String,
        details: Option<Value>,
        hint: Option<String>,
    },
}

impl DiscordError {
    /// Formats an error into a clear, actionable JSON/text message for AI agents.
    pub fn to_agent_message(&self) -> String {
        match self {
            DiscordError::Api {
                status,
                code,
                message,
                details,
                hint,
            } => {
                let mut obj = serde_json::Map::new();
                obj.insert("error".into(), Value::String("discord_api_error".into()));
                obj.insert("http_status".into(), Value::Number((*status).into()));
                if let Some(c) = code {
                    obj.insert("discord_code".into(), Value::Number((*c).into()));
                }
                obj.insert("message".into(), Value::String(message.clone()));
                if let Some(h) = hint {
                    obj.insert("actionable_hint".into(), Value::String(h.clone()));
                }
                if let Some(d) = details {
                    obj.insert("details".into(), d.clone());
                }
                serde_json::to_string_pretty(&Value::Object(obj))
                    .unwrap_or_else(|_| self.to_string())
            }
            other => other.to_string(),
        }
    }
}

/// Maps well-known Discord API error codes and HTTP statuses to actionable guidance
/// grounded in the Discord Developer Documentation.
pub fn hint_for_discord_error(status: u16, code: Option<u64>) -> Option<String> {
    if let Some(c) = code {
        let msg = match c {
            10003 => "Unknown Channel: verify the channel_id snowflake and ensure the bot is in that guild.",
            10004 => "Unknown Guild: verify the guild_id snowflake and confirm the bot has been invited to the server.",
            10007 => "Unknown Member: this user_id is not currently a member of the specified guild.",
            10008 => "Unknown Message: verify the message_id belongs to the given channel_id and was not deleted.",
            10011 => "Unknown Role: verify the role_id exists in this guild.",
            10013 => "Unknown User: verify the user_id snowflake is valid.",
            10014 => "Unknown Emoji: verify the emoji ID or Unicode representation.",
            10015 => "Unknown Webhook: verify the webhook_id (and webhook_token if executing).",
            10026 => "Unknown Ban: this user is not currently banned in the guild.",
            10060 => "Unknown Sticker: verify the sticker_id exists in this guild.",
            10062 => "Unknown Interaction: interaction tokens expire after 3 seconds if unacknowledged.",
            10063 => "Unknown Application Command: verify the command_id and scope (global vs guild).",
            10070 => "Unknown Guild Scheduled Event: verify the event_id exists in this guild.",
            20001 => "Bots cannot use this endpoint (Discord restricts this endpoint to non-bot accounts or deprecated bot access, e.g. POST /guilds).",
            20028 => "Channel or route write rate limit reached. Wait briefly and retry.",
            30001 => "Maximum number of guilds reached. Note: Discord restricts bots from creating guilds once in 10 or more guilds.",
            30003 => "Maximum number of pinned messages reached (50 per channel). Unpin an existing message first.",
            30005 => "Maximum number of guild roles reached (250 per guild).",
            30007 => "Maximum number of webhooks reached (15 per channel).",
            30008 => "Maximum number of emojis reached for this guild's Boost tier.",
            30013 => "Maximum number of guild channels reached (500 per guild).",
            30016 => "Maximum number of invites reached (1,000 per guild).",
            30039 => "Maximum number of stickers reached for this guild's Boost tier.",
            30046 => "Maximum number of guild scheduled events reached.",
            40001 => "Unauthorized: verify DISCORD_BOT_TOKEN is valid and not revoked.",
            40002 => "Account verification required.",
            40005 => "Request entity too large: reduce attachment/media payload size.",
            40007 => "The user is banned from this guild.",
            40009 => "Only one channel can have its parent_id modified per modify_channel_positions call; split category moves into separate calls.",
            40060 => "Interaction has already been acknowledged.",
            50001 => "Missing Access: the bot cannot view this resource. Check VIEW_CHANNEL permission, guild membership, or Privileged Intents (Server Members / Message Content) in the Discord Developer Portal.",
            50005 => "Cannot execute action on a DM channel: this endpoint only works in guild channels.",
            50006 => "Cannot send an empty message: supply content, embeds, components, sticker_ids, or a poll.",
            50007 => "Cannot send messages to this user: the user does not share a mutual guild with the bot, disabled DMs from server members, or blocked the bot.",
            50008 => "Cannot send messages in a non-text channel.",
            50013 => "Missing Permissions: ensure the bot has the required permission bitflag (note: PIN_MESSAGES was separated from MANAGE_MESSAGES on Jan 12, 2026) AND that the bot's highest role sits strictly above any target role or member in the role hierarchy.",
            50014 => "Invalid authentication token: check DISCORD_BOT_TOKEN.",
            50019 => "A message can only be pinned to the channel it was sent in.",
            50021 => "Cannot execute action on a system message.",
            50034 => "Bulk delete only supports messages under 14 days old. Delete older messages individually with delete_message, or pass filter_old=true.",
            50035 => "Invalid Form Body: inspect the 'details' field for exact schema/range violations.",
            50074 => "Cannot delete a channel required for Community guilds (rules, public updates, or safety alerts channel).",
            50083 => "Thread is archived: unarchive it first via modify_channel with archived=false.",
            50109 => "Request body contains invalid JSON.",
            150006 => "A Stage instance is already open for this Stage channel.",
            160002 => "Cannot reply without permission to read message history (READ_MESSAGE_HISTORY).",
            160004 => "A thread has already been created for this message.",
            160005 => "Thread is locked: unlock it first via modify_channel (requires MANAGE_THREADS).",
            200000 | 200001 => "Blocked by guild Auto Moderation rule.",
            500000 => "Failed to ban users: none of the supplied user_ids could be banned (e.g. guild owner, role hierarchy, or already banned).",
            _ => return status_hint(status),
        };
        return Some(msg.to_string());
    }
    status_hint(status)
}

fn status_hint(status: u16) -> Option<String> {
    let msg = match status {
        401 => "Unauthorized: verify DISCORD_BOT_TOKEN is set and valid.",
        403 => "Forbidden: bot lacks required permissions, role hierarchy position, or privileged intents.",
        404 => "Not Found: verify all snowflake IDs (guild_id, channel_id, message_id, role_id, user_id).",
        429 => "Too Many Requests: Discord rate limit hit; slow down request concurrency.",
        500..=599 => "Discord upstream server error; safe to retry after a brief delay.",
        _ => return None,
    };
    Some(msg.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_discord_codes_to_hints() {
        assert!(hint_for_discord_error(403, Some(50013))
            .unwrap()
            .contains("PIN_MESSAGES"));
        assert!(hint_for_discord_error(400, Some(50034))
            .unwrap()
            .contains("14 days"));
        assert!(hint_for_discord_error(403, Some(50007))
            .unwrap()
            .contains("mutual guild"));
    }
}
