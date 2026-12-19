use base64::Engine;
use reqwest::multipart;
use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::client::DiscordClient;
use crate::error::DiscordError;
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuildIdExprParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageGuildEmojiParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'create' (requires CREATE_GUILD_EXPRESSIONS), 'modify', or 'delete' (requires MANAGE_GUILD_EXPRESSIONS).")]
    pub action: String,
    #[schemars(description = "Emoji snowflake ID (required for 'modify' and 'delete').")]
    pub emoji_id: Option<String>,
    #[schemars(description = "Emoji name (2-32 alphanumeric/underscore chars; required for 'create').")]
    pub name: Option<String>,
    #[schemars(description = "For 'create': base64 image data URI (PNG/JPEG/GIF, max 256 KB).")]
    pub image: Option<String>,
    #[schemars(description = "Optional array of role snowflake IDs allowed to use this emoji.")]
    pub roles: Option<Vec<String>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageGuildStickerParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'get', 'create', 'modify', or 'delete'.")]
    pub action: String,
    #[schemars(description = "Sticker snowflake ID (required for 'get', 'modify', 'delete').")]
    pub sticker_id: Option<String>,
    #[schemars(description = "Sticker name (2-30 characters; required for 'create').")]
    pub name: Option<String>,
    #[schemars(description = "Sticker description (empty or 2-100 characters).")]
    pub description: Option<String>,
    #[schemars(description = "Autocomplete/suggestion tags (e.g. a Unicode emoji name like 'smile'; max 200 chars; required for 'create').")]
    pub tags: Option<String>,
    #[schemars(description = "For 'create': base64-encoded raw PNG, APNG, or GIF image bytes (max 512 KB, 320x320 recommended).")]
    pub file_base64: Option<String>,
    #[schemars(description = "For 'create': MIME type ('image/png', 'image/apng', or 'image/gif'; default 'image/png').")]
    pub file_mime: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListSoundboardSoundsParams {
    #[schemars(description = "Optional guild_id. If provided, lists that guild's custom soundboard sounds; if omitted, lists Discord's default soundboard sounds.")]
    pub guild_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageSoundboardSoundParams {
    #[schemars(description = "Action: 'create', 'modify', 'delete', or 'send' (play a sound in a voice channel).")]
    pub action: String,
    #[schemars(description = "Guild snowflake ID (required for 'create', 'modify', 'delete').")]
    pub guild_id: Option<String>,
    #[schemars(description = "Sound snowflake ID (required for 'modify', 'delete', 'send').")]
    pub sound_id: Option<String>,
    #[schemars(description = "For 'send': voice channel snowflake ID to play the sound in.")]
    pub channel_id: Option<String>,
    #[schemars(description = "For 'send': source_guild_id if playing a custom sound from a guild.")]
    pub source_guild_id: Option<String>,
    #[schemars(description = "Sound name (2-32 characters; required for 'create').")]
    pub name: Option<String>,
    #[schemars(description = "For 'create': base64 data URI of MP3 or OGG audio (max 512 KB, max 5.2 seconds).")]
    pub sound: Option<String>,
    #[schemars(description = "Volume multiplier between 0.0 and 1.0 (default 1.0).")]
    pub volume: Option<f64>,
    #[schemars(description = "Custom emoji snowflake ID for the soundboard button.")]
    pub emoji_id: Option<String>,
    #[schemars(description = "Unicode emoji name for the soundboard button.")]
    pub emoji_name: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListApplicationEmojisParams {
    #[schemars(description = "Optional application_id (auto-resolved from GET /oauth2/applications/@me if omitted).")]
    pub application_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageApplicationEmojiParams {
    #[schemars(description = "Action: 'get', 'create', 'modify', or 'delete'. Applications can own up to 2,000 emojis usable across all servers.")]
    pub action: String,
    #[schemars(description = "Optional application_id (auto-resolved if omitted).")]
    pub application_id: Option<String>,
    #[schemars(description = "Emoji snowflake ID (required for 'get', 'modify', and 'delete').")]
    pub emoji_id: Option<String>,
    #[schemars(description = "Unique emoji name (2-32 alphanumeric/underscore chars; required for 'create' and 'modify').")]
    pub name: Option<String>,
    #[schemars(description = "For 'create': base64 image data URI (PNG/JPEG/GIF/WebP/AVIF, max 256 KiB).")]
    pub image: Option<String>,
}

#[tool_router(router = expression_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List all custom emojis in a guild.")]
    async fn list_guild_emojis(
        &self,
        Parameters(params): Parameters<GuildIdExprParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/emojis", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create, modify, or delete a custom guild emoji. Requires CREATE_GUILD_EXPRESSIONS / MANAGE_GUILD_EXPRESSIONS.")]
    async fn manage_guild_emoji(
        &self,
        Parameters(params): Parameters<ManageGuildEmojiParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "create" => {
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name is required when action='create'.".into(),
                        ));
                    }
                };
                let image = match params.image {
                    Some(img) => img,
                    None => {
                        return err_result(DiscordError::Validation(
                            "image (base64 data URI) is required when action='create'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("name".into(), Value::String(name));
                body.insert("image".into(), Value::String(image));
                insert_opt(&mut body, "roles", params.roles);
                let path = format!("/guilds/{}/emojis", params.guild_id);
                to_tool_result(
                    self.client
                        .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "modify" => {
                let eid = match params.emoji_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "emoji_id is required when action='modify'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&eid, "emoji_id") {
                    return err_result(e);
                }
                let mut body = Map::new();
                insert_opt(&mut body, "name", params.name);
                insert_opt(&mut body, "roles", params.roles);
                let path = format!("/guilds/{}/emojis/{eid}", params.guild_id);
                to_tool_result(
                    self.client
                        .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "delete" => {
                let eid = match params.emoji_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "emoji_id is required when action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&eid, "emoji_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{}/emojis/{eid}", params.guild_id);
                to_tool_result(
                    self.client
                        .delete(&path, params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'create', 'modify', or 'delete'."
            ))),
        }
    }

    #[tool(description = "List all custom stickers in a guild.")]
    async fn list_guild_stickers(
        &self,
        Parameters(params): Parameters<GuildIdExprParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/stickers", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Get, create (multipart upload), modify, or delete a custom guild sticker.")]
    async fn manage_guild_sticker(
        &self,
        Parameters(params): Parameters<ManageGuildStickerParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "get" => {
                let sid = match params.sticker_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "sticker_id is required when action='get'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&sid, "sticker_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{}/stickers/{sid}", params.guild_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "create" => {
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name is required when action='create'.".into(),
                        ));
                    }
                };
                let tags = match params.tags {
                    Some(t) => t,
                    None => {
                        return err_result(DiscordError::Validation(
                            "tags is required when action='create'.".into(),
                        ));
                    }
                };
                let b64 = match params.file_base64 {
                    Some(f) => f,
                    None => {
                        return err_result(DiscordError::Validation(
                            "file_base64 is required when action='create'.".into(),
                        ));
                    }
                };
                let raw_b64 = b64.split_once(",").map(|(_, d)| d).unwrap_or(&b64);
                let bytes = match base64::engine::general_purpose::STANDARD.decode(raw_b64.trim()) {
                    Ok(b) => b,
                    Err(e) => {
                        return err_result(DiscordError::Validation(format!(
                            "Invalid file_base64: {e}"
                        )));
                    }
                };
                let mime = params.file_mime.as_deref().unwrap_or("image/png");
                let ext = match mime {
                    "image/gif" => "gif",
                    "image/apng" => "apng",
                    _ => "png",
                };
                let file_part = match multipart::Part::bytes(bytes)
                    .file_name(format!("sticker.{ext}"))
                    .mime_str(mime)
                {
                    Ok(p) => p,
                    Err(e) => {
                        return err_result(DiscordError::Validation(format!(
                            "Invalid file_mime '{mime}': {e}"
                        )));
                    }
                };
                let form = multipart::Form::new()
                    .text("name", name)
                    .text("description", params.description.unwrap_or_default())
                    .text("tags", tags)
                    .part("file", file_part);
                let path = format!("/guilds/{}/stickers", params.guild_id);
                to_tool_result(
                    self.client
                        .post_multipart(&path, form, params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "modify" => {
                let sid = match params.sticker_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "sticker_id is required when action='modify'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&sid, "sticker_id") {
                    return err_result(e);
                }
                let mut body = Map::new();
                insert_opt(&mut body, "name", params.name);
                insert_opt(&mut body, "description", params.description);
                insert_opt(&mut body, "tags", params.tags);
                let path = format!("/guilds/{}/stickers/{sid}", params.guild_id);
                to_tool_result(
                    self.client
                        .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "delete" => {
                let sid = match params.sticker_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "sticker_id is required when action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&sid, "sticker_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{}/stickers/{sid}", params.guild_id);
                to_tool_result(
                    self.client
                        .delete(&path, params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get', 'create', 'modify', or 'delete'."
            ))),
        }
    }

    #[tool(description = "List custom soundboard sounds for a guild (when guild_id is supplied) or Discord's built-in default soundboard sounds (when guild_id is omitted).")]
    async fn list_soundboard_sounds(
        &self,
        Parameters(params): Parameters<ListSoundboardSoundsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match params.guild_id {
            Some(gid) => {
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                format!("/guilds/{gid}/soundboard-sounds")
            }
            None => "/soundboard-default-sounds".to_string(),
        };
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create, modify, or delete a guild soundboard sound, or trigger ('send') a soundboard sound in a voice channel.")]
    async fn manage_soundboard_sound(
        &self,
        Parameters(params): Parameters<ManageSoundboardSoundParams>,
    ) -> Result<CallToolResult, ErrorData> {
        match params.action.to_ascii_lowercase().as_str() {
            "create" => {
                let gid = match params.guild_id {
                    Some(g) => g,
                    None => {
                        return err_result(DiscordError::Validation(
                            "guild_id is required for action='create'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name is required for action='create'.".into(),
                        ));
                    }
                };
                let sound = match params.sound {
                    Some(s) => s,
                    None => {
                        return err_result(DiscordError::Validation(
                            "sound (base64 MP3/OGG data URI) is required for action='create'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("name".into(), Value::String(name));
                body.insert("sound".into(), Value::String(sound));
                insert_opt(&mut body, "volume", params.volume);
                insert_opt(&mut body, "emoji_id", params.emoji_id);
                insert_opt(&mut body, "emoji_name", params.emoji_name);
                let path = format!("/guilds/{gid}/soundboard-sounds");
                to_tool_result(
                    self.client
                        .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "modify" => {
                let (gid, sid) = match (params.guild_id, params.sound_id) {
                    (Some(g), Some(s)) => (g, s),
                    _ => {
                        return err_result(DiscordError::Validation(
                            "guild_id and sound_id are required for action='modify'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                if let Err(e) = DiscordClient::validate_snowflake(&sid, "sound_id") {
                    return err_result(e);
                }
                let mut body = Map::new();
                insert_opt(&mut body, "name", params.name);
                insert_opt(&mut body, "volume", params.volume);
                insert_opt(&mut body, "emoji_id", params.emoji_id);
                insert_opt(&mut body, "emoji_name", params.emoji_name);
                let path = format!("/guilds/{gid}/soundboard-sounds/{sid}");
                to_tool_result(
                    self.client
                        .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "delete" => {
                let (gid, sid) = match (params.guild_id, params.sound_id) {
                    (Some(g), Some(s)) => (g, s),
                    _ => {
                        return err_result(DiscordError::Validation(
                            "guild_id and sound_id are required for action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                if let Err(e) = DiscordClient::validate_snowflake(&sid, "sound_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{gid}/soundboard-sounds/{sid}");
                to_tool_result(
                    self.client
                        .delete(&path, params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "send" => {
                let (cid, sid) = match (params.channel_id, params.sound_id) {
                    (Some(c), Some(s)) => (c, s),
                    _ => {
                        return err_result(DiscordError::Validation(
                            "channel_id and sound_id are required for action='send'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "channel_id") {
                    return err_result(e);
                }
                if let Err(e) = DiscordClient::validate_snowflake(&sid, "sound_id") {
                    return err_result(e);
                }
                let mut body = Map::new();
                body.insert("sound_id".into(), Value::String(sid));
                insert_opt(&mut body, "source_guild_id", params.source_guild_id);
                let path = format!("/channels/{cid}/send-soundboard-sound");
                to_tool_result(self.client.post(&path, Some(&Value::Object(body)), None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'create', 'modify', 'delete', or 'send'."
            ))),
        }
    }

    #[tool(description = "List all application-owned emojis for this bot (up to 2,000 emojis usable across every server without consuming guild emoji slots).")]
    async fn list_application_emojis(
        &self,
        Parameters(params): Parameters<ListApplicationEmojisParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let path = format!("/applications/{app_id}/emojis");
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Get, create, modify, or delete an application-owned emoji (usable by the bot in any server). Max 2,000 emojis per app, max 256 KiB per image.")]
    async fn manage_application_emoji(
        &self,
        Parameters(params): Parameters<ManageApplicationEmojiParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        match params.action.to_ascii_lowercase().as_str() {
            "get" => {
                let eid = match params.emoji_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "emoji_id is required for action='get'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&eid, "emoji_id") {
                    return err_result(e);
                }
                let path = format!("/applications/{app_id}/emojis/{eid}");
                to_tool_result(self.client.get(&path, None).await)
            }
            "create" => {
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name is required for action='create'.".into(),
                        ));
                    }
                };
                let image = match params.image {
                    Some(img) => img,
                    None => {
                        return err_result(DiscordError::Validation(
                            "image (base64 data URI) is required for action='create'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("name".into(), Value::String(name));
                body.insert("image".into(), Value::String(image));
                let path = format!("/applications/{app_id}/emojis");
                to_tool_result(self.client.post(&path, Some(&Value::Object(body)), None).await)
            }
            "modify" => {
                let eid = match params.emoji_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "emoji_id is required for action='modify'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&eid, "emoji_id") {
                    return err_result(e);
                }
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name is required for action='modify'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("name".into(), Value::String(name));
                let path = format!("/applications/{app_id}/emojis/{eid}");
                to_tool_result(self.client.patch(&path, &Value::Object(body), None).await)
            }
            "delete" => {
                let eid = match params.emoji_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "emoji_id is required for action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&eid, "emoji_id") {
                    return err_result(e);
                }
                let path = format!("/applications/{app_id}/emojis/{eid}");
                to_tool_result(self.client.delete(&path, None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get', 'create', 'modify', or 'delete'."
            ))),
        }
    }
}
