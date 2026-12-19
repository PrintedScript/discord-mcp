use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::capabilities::bot_capabilities_guide;
use crate::client::DiscordClient;
use crate::permissions::{decode_permissions, encode_permissions};
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, ok_json, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyBotProfileParams {
    #[schemars(description = "New bot username (2-32 characters). Subject to strict Discord rate limits.")]
    pub username: Option<String>,
    #[schemars(description = "Base64 data URI for the bot's avatar (e.g. 'data:image/png;base64,...'), or empty string to clear.")]
    pub avatar: Option<String>,
    #[schemars(description = "Base64 data URI for the bot's banner, or empty string to clear.")]
    pub banner: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListBotGuildsParams {
    #[schemars(description = "Get guilds before this guild ID (snowflake).")]
    pub before: Option<String>,
    #[schemars(description = "Get guilds after this guild ID (snowflake).")]
    pub after: Option<String>,
    #[schemars(description = "Max number of guilds to return (1-200, default 200).")]
    pub limit: Option<u32>,
    #[schemars(description = "Include approximate member and presence counts.")]
    pub with_counts: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LeaveGuildParams {
    #[schemars(description = "Snowflake ID of the guild to leave.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BotCapabilitiesParams {
    #[schemars(description = "Optional numeric permission bitfield (as string) to decode into permission names.")]
    pub decode_bitfield: Option<String>,
    #[schemars(description = "Optional list of permission names (e.g. ['VIEW_CHANNEL', 'SEND_MESSAGES', 'PIN_MESSAGES']) to encode into a bitfield.")]
    pub encode_permissions: Option<Vec<String>>,
}

#[tool_router(router = bot_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Get the bot's own Discord user profile and OAuth2 application metadata (application ID, flags, approximate guild count, and invite URL helper).")]
    async fn get_bot_info(&self) -> Result<CallToolResult, ErrorData> {
        let user = match self.client.get("/users/@me", None).await {
            Ok(v) => v,
            Err(e) => return err_result(e),
        };
        let app = self.client.get("/oauth2/applications/@me", None).await.ok();
        let app_id = app
            .as_ref()
            .and_then(|a| a.get("id"))
            .and_then(|v| v.as_str())
            .or_else(|| user.get("id").and_then(|v| v.as_str()));
        let invite_url_template = app_id.map(|id| {
            format!(
                "https://discord.com/oauth2/authorize?client_id={id}&scope=bot%20applications.commands&permissions=0"
            )
        });
        ok_json(&json!({
            "bot_user": user,
            "application": app,
            "invite_url_template": invite_url_template,
            "note": "Bots cannot join servers via invite links. A server member with MANAGE_GUILD must authorize the bot via the OAuth2 URL."
        }))
    }

    #[tool(description = "Update the bot's own global username, avatar, or banner.")]
    async fn modify_bot_profile(
        &self,
        Parameters(params): Parameters<ModifyBotProfileParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut body = Map::new();
        insert_opt(&mut body, "username", params.username);
        if let Some(av) = params.avatar {
            body.insert(
                "avatar".into(),
                if av.is_empty() { Value::Null } else { Value::String(av) },
            );
        }
        if let Some(bn) = params.banner {
            body.insert(
                "banner".into(),
                if bn.is_empty() { Value::Null } else { Value::String(bn) },
            );
        }
        to_tool_result(self.client.patch("/users/@me", &Value::Object(body), None).await)
    }

    #[tool(description = "List all Discord servers (guilds) the bot is currently a member of.")]
    async fn list_bot_guilds(
        &self,
        Parameters(params): Parameters<ListBotGuildsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut query = Vec::new();
        if let Some(before) = params.before {
            if let Err(e) = DiscordClient::validate_snowflake(&before, "before") {
                return err_result(e);
            }
            query.push(("before".into(), before));
        }
        if let Some(after) = params.after {
            if let Err(e) = DiscordClient::validate_snowflake(&after, "after") {
                return err_result(e);
            }
            query.push(("after".into(), after));
        }
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 200).to_string()));
        }
        if let Some(with_counts) = params.with_counts {
            query.push(("with_counts".into(), with_counts.to_string()));
        }
        to_tool_result(self.client.get("/users/@me/guilds", Some(&query)).await)
    }

    #[tool(description = "Make the bot leave a Discord server (guild). Irreversible unless re-invited by a server admin.")]
    async fn leave_guild(
        &self,
        Parameters(params): Parameters<LeaveGuildParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/users/@me/guilds/{}", params.guild_id);
        to_tool_result(self.client.delete(&path, None).await)
    }

    #[tool(description = "Return the authoritative Discord Bot API v10 capabilities & limitations guide (what bots can and cannot do, channel types, privileged intents, and all permission bitflags). Optionally encode permission names into a bitfield or decode a bitfield into permission names.")]
    async fn get_discord_bot_capabilities(
        &self,
        Parameters(params): Parameters<BotCapabilitiesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if params.decode_bitfield.is_some() || params.encode_permissions.is_some() {
            let mut out = Map::new();
            if let Some(raw) = params.decode_bitfield {
                match raw.trim().parse::<u64>() {
                    Ok(bits) => {
                        out.insert("decoded_bitfield".into(), Value::String(bits.to_string()));
                        out.insert("decoded_permissions".into(), json!(decode_permissions(bits)));
                    }
                    Err(_) => {
                        return err_result(crate::error::DiscordError::Validation(format!(
                            "Invalid decode_bitfield '{raw}': expected an unsigned 64-bit integer string."
                        )));
                    }
                }
            }
            if let Some(names) = params.encode_permissions {
                match encode_permissions(&names) {
                    Ok(bits) => {
                        out.insert("encoded_bitfield".into(), Value::String(bits.to_string()));
                        out.insert("encoded_hex".into(), Value::String(format!("0x{bits:x}")));
                        out.insert("encoded_permissions".into(), json!(decode_permissions(bits)));
                    }
                    Err(e) => return err_result(e),
                }
            }
            return ok_json(&Value::Object(out));
        }

        ok_json(&bot_capabilities_guide())
    }
}
