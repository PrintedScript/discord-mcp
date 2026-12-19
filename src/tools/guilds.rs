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
pub struct GetGuildParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Include approximate_member_count and approximate_presence_count (default true).")]
    pub with_counts: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuildIdParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateGuildParams {
    #[schemars(description = "Name of the new guild (2-100 characters). Bot MUST currently be in fewer than 10 guilds.")]
    pub name: String,
    #[schemars(description = "Optional base64 image data URI for the guild icon.")]
    pub icon: Option<String>,
    #[schemars(description = "Verification level: 0=NONE, 1=LOW, 2=MEDIUM, 3=HIGH, 4=VERY_HIGH.")]
    pub verification_level: Option<u8>,
    #[schemars(description = "Default message notification level: 0=ALL_MESSAGES, 1=ONLY_MENTIONS.")]
    pub default_message_notifications: Option<u8>,
    #[schemars(description = "Explicit content filter: 0=DISABLED, 1=MEMBERS_WITHOUT_ROLES, 2=ALL_MEMBERS.")]
    pub explicit_content_filter: Option<u8>,
    #[schemars(description = "Optional initial roles array (partial role objects per Discord API).")]
    pub roles: Option<Vec<Value>>,
    #[schemars(description = "Optional initial channels array (partial channel objects per Discord API).")]
    pub channels: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyGuildParams {
    #[schemars(description = "Snowflake ID of the guild to modify. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "New guild name (2-100 characters).")]
    pub name: Option<String>,
    #[schemars(description = "Server description (Community/Discoverable guilds).")]
    pub description: Option<String>,
    #[schemars(description = "Verification level (0-4).")]
    pub verification_level: Option<u8>,
    #[schemars(description = "Default message notifications (0=ALL_MESSAGES, 1=ONLY_MENTIONS).")]
    pub default_message_notifications: Option<u8>,
    #[schemars(description = "Explicit content filter (0=DISABLED, 1=MEMBERS_WITHOUT_ROLES, 2=ALL_MEMBERS).")]
    pub explicit_content_filter: Option<u8>,
    #[schemars(description = "Snowflake ID of AFK voice channel (or empty string to clear).")]
    pub afk_channel_id: Option<String>,
    #[schemars(description = "AFK timeout in seconds (60, 300, 900, 1800, 3600).")]
    pub afk_timeout: Option<u32>,
    #[schemars(description = "Snowflake ID of system messages channel (or empty string to clear).")]
    pub system_channel_id: Option<String>,
    #[schemars(description = "System channel flags bitfield.")]
    pub system_channel_flags: Option<u32>,
    #[schemars(description = "Snowflake ID of Community rules channel (or '1' to auto-create).")]
    pub rules_channel_id: Option<String>,
    #[schemars(description = "Snowflake ID of Community public updates channel (or '1' to auto-create).")]
    pub public_updates_channel_id: Option<String>,
    #[schemars(description = "Snowflake ID of Community safety alerts channel.")]
    pub safety_alerts_channel_id: Option<String>,
    #[schemars(description = "Preferred locale for Community servers (e.g. 'en-US').")]
    pub preferred_locale: Option<String>,
    #[schemars(description = "Enabled guild features array (e.g. ['COMMUNITY']).")]
    pub features: Option<Vec<String>>,
    #[schemars(description = "Base64 image data URI for guild icon.")]
    pub icon: Option<String>,
    #[schemars(description = "Base64 image data URI for guild banner.")]
    pub banner: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageWidgetParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'get' (read settings), 'get_data' (public widget.json), or 'modify' (update enabled/channel_id).")]
    pub action: String,
    #[schemars(description = "For action='modify': whether the widget is enabled.")]
    pub enabled: Option<bool>,
    #[schemars(description = "For action='modify': invite channel_id (or empty string to clear).")]
    pub channel_id: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageWelcomeScreenParams {
    #[schemars(description = "Snowflake ID of the Community guild.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'get' or 'modify'.")]
    pub action: String,
    #[schemars(description = "For action='modify': whether the welcome screen is enabled.")]
    pub enabled: Option<bool>,
    #[schemars(description = "For action='modify': server welcome description.")]
    pub description: Option<String>,
    #[schemars(description = "For action='modify': array of welcome_channels objects ({channel_id, description, emoji_id?, emoji_name?}).")]
    pub welcome_channels: Option<Vec<Value>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageOnboardingParams {
    #[schemars(description = "Snowflake ID of the Community guild.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'get' or 'modify'.")]
    pub action: String,
    #[schemars(description = "For action='modify': complete Guild Onboarding payload (prompts, default_channel_ids, enabled, mode).")]
    pub payload: Option<Value>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyIncidentActionsParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "ISO8601 timestamp (up to 24h from now) until which invites are paused, or empty string to clear/unpause.")]
    pub invites_disabled_until: Option<String>,
    #[schemars(description = "ISO8601 timestamp (up to 24h from now) until which direct messages are paused, or empty string to clear/unpause.")]
    pub dms_disabled_until: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetAuditLogParams {
    #[schemars(description = "Snowflake ID of the guild. Requires VIEW_AUDIT_LOG.")]
    pub guild_id: String,
    #[schemars(description = "Filter entries by actor user_id.")]
    pub user_id: Option<String>,
    #[schemars(description = "Filter entries by numeric Audit Log Event action_type (e.g. 10=CHANNEL_CREATE, 22=MEMBER_BAN_ADD, 30=ROLE_CREATE).")]
    pub action_type: Option<u32>,
    #[schemars(description = "Filter entries before this audit log entry ID.")]
    pub before: Option<String>,
    #[schemars(description = "Filter entries after this audit log entry ID.")]
    pub after: Option<String>,
    #[schemars(description = "Maximum number of entries to return (1-100, default 50).")]
    pub limit: Option<u32>,
}

#[tool_router(router = guild_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Get full metadata, roles, features, and approximate member counts for a Discord server (guild).")]
    async fn get_guild(
        &self,
        Parameters(params): Parameters<GetGuildParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let with_counts = params.with_counts.unwrap_or(true);
        let query = vec![("with_counts".into(), with_counts.to_string())];
        let path = format!("/guilds/{}", params.guild_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Get public preview metadata for a discoverable Discord server (works even if the bot is not a member).")]
    async fn get_guild_preview(
        &self,
        Parameters(params): Parameters<GuildIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/preview", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create a new Discord server (guild). Discord restricts this endpoint to bots in fewer than 10 guilds.")]
    async fn create_guild(
        &self,
        Parameters(params): Parameters<CreateGuildParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if params.name.trim().len() < 2 || params.name.trim().len() > 100 {
            return err_result(DiscordError::Validation(
                "Guild name must be between 2 and 100 characters.".into(),
            ));
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        insert_opt(&mut body, "icon", params.icon);
        insert_opt(&mut body, "verification_level", params.verification_level);
        insert_opt(
            &mut body,
            "default_message_notifications",
            params.default_message_notifications,
        );
        insert_opt(
            &mut body,
            "explicit_content_filter",
            params.explicit_content_filter,
        );
        insert_opt(&mut body, "roles", params.roles);
        insert_opt(&mut body, "channels", params.channels);
        to_tool_result(
            self.client
                .post("/guilds", Some(&Value::Object(body)), None)
                .await,
        )
    }

    #[tool(description = "Modify a Discord server's settings (name, description, verification, content filter, system/rules/updates/safety channels, AFK, locale, features, icon/banner). Requires MANAGE_GUILD.")]
    async fn modify_guild(
        &self,
        Parameters(params): Parameters<ModifyGuildParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        insert_opt(&mut body, "description", params.description);
        insert_opt(&mut body, "verification_level", params.verification_level);
        insert_opt(
            &mut body,
            "default_message_notifications",
            params.default_message_notifications,
        );
        insert_opt(
            &mut body,
            "explicit_content_filter",
            params.explicit_content_filter,
        );
        if let Some(afk) = params.afk_channel_id {
            body.insert(
                "afk_channel_id".into(),
                if afk.is_empty() { Value::Null } else { Value::String(afk) },
            );
        }
        insert_opt(&mut body, "afk_timeout", params.afk_timeout);
        if let Some(sys) = params.system_channel_id {
            body.insert(
                "system_channel_id".into(),
                if sys.is_empty() { Value::Null } else { Value::String(sys) },
            );
        }
        insert_opt(&mut body, "system_channel_flags", params.system_channel_flags);
        insert_opt(&mut body, "rules_channel_id", params.rules_channel_id);
        insert_opt(
            &mut body,
            "public_updates_channel_id",
            params.public_updates_channel_id,
        );
        insert_opt(
            &mut body,
            "safety_alerts_channel_id",
            params.safety_alerts_channel_id,
        );
        insert_opt(&mut body, "preferred_locale", params.preferred_locale);
        insert_opt(&mut body, "features", params.features);
        insert_opt(&mut body, "icon", params.icon);
        insert_opt(&mut body, "banner", params.banner);

        let path = format!("/guilds/{}", params.guild_id);
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Permanently delete a Discord server (guild). Only succeeds if the bot account is the guild owner.")]
    async fn delete_guild(
        &self,
        Parameters(params): Parameters<GuildIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}", params.guild_id);
        to_tool_result(self.client.delete(&path, None).await)
    }

    #[tool(description = "Get or modify a guild's Server Widget settings (or read public widget JSON).")]
    async fn manage_guild_widget(
        &self,
        Parameters(params): Parameters<ManageWidgetParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "get" => {
                let path = format!("/guilds/{}/widget", params.guild_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "get_data" => {
                let path = format!("/guilds/{}/widget.json", params.guild_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "modify" => {
                let mut body = Map::new();
                insert_opt(&mut body, "enabled", params.enabled);
                if let Some(cid) = params.channel_id {
                    body.insert(
                        "channel_id".into(),
                        if cid.is_empty() { Value::Null } else { Value::String(cid) },
                    );
                }
                let path = format!("/guilds/{}/widget", params.guild_id);
                to_tool_result(
                    self.client
                        .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get', 'get_data', or 'modify'."
            ))),
        }
    }

    #[tool(description = "Read a guild's Vanity URL invite code and usage count (read-only; bots cannot modify vanity URLs). Requires MANAGE_GUILD.")]
    async fn get_guild_vanity_url(
        &self,
        Parameters(params): Parameters<GuildIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/vanity-url", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Get or modify a Community guild's Welcome Screen configuration.")]
    async fn manage_welcome_screen(
        &self,
        Parameters(params): Parameters<ManageWelcomeScreenParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/welcome-screen", params.guild_id);
        match params.action.to_ascii_lowercase().as_str() {
            "get" => to_tool_result(self.client.get(&path, None).await),
            "modify" => {
                let mut body = Map::new();
                insert_opt(&mut body, "enabled", params.enabled);
                insert_opt(&mut body, "description", params.description);
                insert_opt(&mut body, "welcome_channels", params.welcome_channels);
                to_tool_result(
                    self.client
                        .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get' or 'modify'."
            ))),
        }
    }

    #[tool(description = "Get or update a Community guild's Server Onboarding flow (prompts, default channels, mode). Requires MANAGE_GUILD + MANAGE_ROLES to modify.")]
    async fn manage_guild_onboarding(
        &self,
        Parameters(params): Parameters<ManageOnboardingParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/onboarding", params.guild_id);
        match params.action.to_ascii_lowercase().as_str() {
            "get" => to_tool_result(self.client.get(&path, None).await),
            "modify" => {
                let payload = match params.payload {
                    Some(p) => p,
                    None => {
                        return err_result(DiscordError::Validation(
                            "payload is required when action='modify'.".into(),
                        ));
                    }
                };
                to_tool_result(
                    self.client
                        .put(&path, Some(&payload), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get' or 'modify'."
            ))),
        }
    }

    #[tool(description = "Pause or unpause server invites and/or member direct messages during a raid or safety incident. Requires MANAGE_GUILD.")]
    async fn modify_guild_incident_actions(
        &self,
        Parameters(params): Parameters<ModifyIncidentActionsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        if let Some(inv) = params.invites_disabled_until {
            body.insert(
                "invites_disabled_until".into(),
                if inv.is_empty() { Value::Null } else { Value::String(inv) },
            );
        }
        if let Some(dms) = params.dms_disabled_until {
            body.insert(
                "dms_disabled_until".into(),
                if dms.is_empty() { Value::Null } else { Value::String(dms) },
            );
        }
        let path = format!("/guilds/{}/incident-actions", params.guild_id);
        to_tool_result(self.client.put(&path, Some(&Value::Object(body)), None).await)
    }

    #[tool(description = "Query a guild's Audit Log to inspect administrative changes. Requires VIEW_AUDIT_LOG.")]
    async fn get_audit_log(
        &self,
        Parameters(params): Parameters<GetAuditLogParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut query = Vec::new();
        if let Some(uid) = params.user_id {
            if let Err(e) = DiscordClient::validate_snowflake(&uid, "user_id") {
                return err_result(e);
            }
            query.push(("user_id".into(), uid));
        }
        if let Some(at) = params.action_type {
            query.push(("action_type".into(), at.to_string()));
        }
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
            query.push(("limit".into(), limit.clamp(1, 100).to_string()));
        }
        let path = format!("/guilds/{}/audit-logs", params.guild_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }
}
