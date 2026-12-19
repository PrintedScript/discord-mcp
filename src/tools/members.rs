use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::client::DiscordClient;
use crate::error::DiscordError;
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UserIdParams {
    #[schemars(description = "Snowflake ID of the Discord user.")]
    pub user_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListMembersParams {
    #[schemars(description = "Snowflake ID of the guild. Requires the Server Members privileged intent enabled in the Discord Developer Portal.")]
    pub guild_id: String,
    #[schemars(description = "Max members to return (1-1000, default 100).")]
    pub limit: Option<u32>,
    #[schemars(description = "Highest user_id from previous page for pagination.")]
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchMembersParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Prefix string to match against member usernames or nicknames.")]
    pub query: String,
    #[schemars(description = "Max members to return (1-1000, default 10).")]
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MemberRefParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the member.")]
    pub user_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyMemberParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the member (must sit below the bot's highest role).")]
    pub user_id: String,
    #[schemars(description = "New nickname (empty string clears nickname). Requires MANAGE_NICKNAMES.")]
    pub nick: Option<String>,
    #[schemars(description = "Complete replacement array of role snowflake IDs. Requires MANAGE_ROLES.")]
    pub roles: Option<Vec<String>>,
    #[schemars(description = "Server-mute in voice channels. Requires MUTE_MEMBERS.")]
    pub mute: Option<bool>,
    #[schemars(description = "Server-deafen in voice channels. Requires DEAFEN_MEMBERS.")]
    pub deaf: Option<bool>,
    #[schemars(description = "Move member to a voice channel ID, or empty string to disconnect from voice. Requires MOVE_MEMBERS.")]
    pub channel_id: Option<String>,
    #[schemars(description = "Timeout expiration ISO8601 timestamp (up to 28 days from now), or empty string to remove timeout. Requires MODERATE_MEMBERS.")]
    pub communication_disabled_until: Option<String>,
    #[schemars(description = "Guild member flags bitfield.")]
    pub flags: Option<u32>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyBotNicknameParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "New nickname for the bot in this guild (or empty string to clear). Requires CHANGE_NICKNAME.")]
    pub nick: Option<String>,
    #[schemars(description = "Optional guild-specific bio for the bot.")]
    pub bio: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageMemberRoleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_ROLES.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the member.")]
    pub user_id: String,
    #[schemars(description = "Snowflake ID of the role (must sit strictly below the bot's highest role).")]
    pub role_id: String,
    #[schemars(description = "Action: 'add' or 'remove'.")]
    pub action: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct KickMemberParams {
    #[schemars(description = "Snowflake ID of the guild. Requires KICK_MEMBERS.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the member to kick (must sit strictly below the bot's highest role).")]
    pub user_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListBansParams {
    #[schemars(description = "Snowflake ID of the guild. Requires BAN_MEMBERS.")]
    pub guild_id: String,
    #[schemars(description = "Optional user_id to look up a single ban record instead of listing all bans.")]
    pub user_id: Option<String>,
    #[schemars(description = "Max bans to return (1-1000, default 1000).")]
    pub limit: Option<u32>,
    #[schemars(description = "Consider only users before this user ID.")]
    pub before: Option<String>,
    #[schemars(description = "Consider only users after this user ID.")]
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BanMemberParams {
    #[schemars(description = "Snowflake ID of the guild. Requires BAN_MEMBERS.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the user to ban (does not need to currently be in the guild).")]
    pub user_id: String,
    #[schemars(description = "Seconds of message history to delete (0 to 604800 = 7 days, default 0).")]
    pub delete_message_seconds: Option<u32>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UnbanMemberParams {
    #[schemars(description = "Snowflake ID of the guild. Requires BAN_MEMBERS.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the banned user to unban.")]
    pub user_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BulkBanMembersParams {
    #[schemars(description = "Snowflake ID of the guild. Requires BAN_MEMBERS + MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "1 to 200 user snowflake IDs to ban simultaneously.")]
    pub user_ids: Vec<String>,
    #[schemars(description = "Seconds of message history to delete (0 to 604800 = 7 days, default 0).")]
    pub delete_message_seconds: Option<u32>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PruneMembersParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD + KICK_MEMBERS.")]
    pub guild_id: String,
    #[schemars(description = "Mode: 'preview' (dry-run count only) or 'execute' (actually kick inactive members).")]
    pub mode: String,
    #[schemars(description = "Number of days of inactivity (1-30, default 7).")]
    pub days: Option<u32>,
    #[schemars(description = "Optional role snowflake IDs to include in pruning (by default members with roles are excluded).")]
    pub include_roles: Option<Vec<String>>,
    #[schemars(description = "For mode='execute': whether to compute and return the pruned count (default true; set false for huge guilds).")]
    pub compute_prune_count: Option<bool>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[tool_router(router = member_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Fetch a global Discord user object by user_id.")]
    async fn get_user(
        &self,
        Parameters(params): Parameters<UserIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        let path = format!("/users/{}", params.user_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Open (or retrieve) a DM channel with a user, returning a channel_id you can pass to send_message. Note: Bots can only DM users who share a mutual guild, allow server DMs, and have not blocked the bot.")]
    async fn create_dm_channel(
        &self,
        Parameters(params): Parameters<UserIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        let body = json!({ "recipient_id": params.user_id });
        to_tool_result(self.client.post("/users/@me/channels", Some(&body), None).await)
    }

    #[tool(description = "List members of a guild (up to 1000 per page). Requires the Server Members privileged intent enabled in the Discord Developer Portal.")]
    async fn list_members(
        &self,
        Parameters(params): Parameters<ListMembersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut query = Vec::new();
        query.push((
            "limit".into(),
            params.limit.unwrap_or(100).clamp(1, 1000).to_string(),
        ));
        if let Some(after) = params.after {
            if let Err(e) = DiscordClient::validate_snowflake(&after, "after") {
                return err_result(e);
            }
            query.push(("after".into(), after));
        }
        let path = format!("/guilds/{}/members", params.guild_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Search guild members whose username or nickname starts with the given prefix query.")]
    async fn search_members(
        &self,
        Parameters(params): Parameters<SearchMembersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let query = vec![
            ("query".into(), params.query),
            (
                "limit".into(),
                params.limit.unwrap_or(10).clamp(1, 1000).to_string(),
            ),
        ];
        let path = format!("/guilds/{}/members/search", params.guild_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Get a specific member's profile, roles, join timestamp, and timeout state in a guild.")]
    async fn get_member(
        &self,
        Parameters(params): Parameters<MemberRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/members/{}", params.guild_id, params.user_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Modify a guild member: change nickname, replace roles, voice mute/deafen, move/disconnect voice channel, or apply/clear a communication timeout (up to 28 days). Target must sit below the bot's highest role.")]
    async fn modify_member(
        &self,
        Parameters(params): Parameters<ModifyMemberParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        if let Some(nick) = params.nick {
            body.insert(
                "nick".into(),
                if nick.is_empty() { Value::Null } else { Value::String(nick) },
            );
        }
        insert_opt(&mut body, "roles", params.roles);
        insert_opt(&mut body, "mute", params.mute);
        insert_opt(&mut body, "deaf", params.deaf);
        if let Some(cid) = params.channel_id {
            if cid.is_empty() {
                body.insert("channel_id".into(), Value::Null);
            } else {
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "channel_id") {
                    return err_result(e);
                }
                body.insert("channel_id".into(), Value::String(cid));
            }
        }
        if let Some(until) = params.communication_disabled_until {
            body.insert(
                "communication_disabled_until".into(),
                if until.is_empty() { Value::Null } else { Value::String(until) },
            );
        }
        insert_opt(&mut body, "flags", params.flags);

        let path = format!("/guilds/{}/members/{}", params.guild_id, params.user_id);
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Change the bot's own nickname or bio inside a specific guild.")]
    async fn modify_bot_nickname(
        &self,
        Parameters(params): Parameters<ModifyBotNicknameParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        if let Some(nick) = params.nick {
            body.insert(
                "nick".into(),
                if nick.is_empty() { Value::Null } else { Value::String(nick) },
            );
        }
        insert_opt(&mut body, "bio", params.bio);
        let path = format!("/guilds/{}/members/@me", params.guild_id);
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Add or remove a single role on a guild member without overwriting their other roles. Requires MANAGE_ROLES.")]
    async fn manage_member_role(
        &self,
        Parameters(params): Parameters<ManageMemberRoleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.role_id, "role_id") {
            return err_result(e);
        }
        let path = format!(
            "/guilds/{}/members/{}/roles/{}",
            params.guild_id, params.user_id, params.role_id
        );
        match params.action.to_ascii_lowercase().as_str() {
            "add" => to_tool_result(
                self.client
                    .put(&path, None, params.audit_log_reason.as_deref())
                    .await,
            ),
            "remove" => to_tool_result(
                self.client
                    .delete(&path, params.audit_log_reason.as_deref())
                    .await,
            ),
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'add' or 'remove'."
            ))),
        }
    }

    #[tool(description = "Kick (remove) a member from a guild. Target must sit strictly below the bot's highest role. Requires KICK_MEMBERS.")]
    async fn kick_member(
        &self,
        Parameters(params): Parameters<KickMemberParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/members/{}", params.guild_id, params.user_id);
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "List banned users in a guild, or look up a specific user's ban record by passing user_id. Requires BAN_MEMBERS.")]
    async fn list_bans(
        &self,
        Parameters(params): Parameters<ListBansParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Some(uid) = params.user_id {
            if let Err(e) = DiscordClient::validate_snowflake(&uid, "user_id") {
                return err_result(e);
            }
            let path = format!("/guilds/{}/bans/{uid}", params.guild_id);
            return to_tool_result(self.client.get(&path, None).await);
        }
        let mut query = Vec::new();
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 1000).to_string()));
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
        let path = format!("/guilds/{}/bans", params.guild_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Ban a user from a guild and optionally delete up to 7 days (604800s) of their recent messages. Requires BAN_MEMBERS.")]
    async fn ban_member(
        &self,
        Parameters(params): Parameters<BanMemberParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        if let Some(secs) = params.delete_message_seconds {
            if secs > 604_800 {
                return err_result(DiscordError::Validation(
                    "delete_message_seconds must be between 0 and 604800 (7 days).".into(),
                ));
            }
        }
        let mut body = Map::new();
        insert_opt(&mut body, "delete_message_seconds", params.delete_message_seconds);
        let path = format!("/guilds/{}/bans/{}", params.guild_id, params.user_id);
        to_tool_result(
            self.client
                .put(
                    &path,
                    Some(&Value::Object(body)),
                    params.audit_log_reason.as_deref(),
                )
                .await,
        )
    }

    #[tool(description = "Remove a ban for a user in a guild. Requires BAN_MEMBERS.")]
    async fn unban_member(
        &self,
        Parameters(params): Parameters<UnbanMemberParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.user_id, "user_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/bans/{}", params.guild_id, params.user_id);
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Ban up to 200 users simultaneously in a guild (e.g. anti-raid response). Requires BAN_MEMBERS + MANAGE_GUILD.")]
    async fn bulk_ban_members(
        &self,
        Parameters(params): Parameters<BulkBanMembersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if params.user_ids.is_empty() || params.user_ids.len() > 200 {
            return err_result(DiscordError::Validation(
                "user_ids must contain between 1 and 200 user snowflakes.".into(),
            ));
        }
        for uid in &params.user_ids {
            if let Err(e) = DiscordClient::validate_snowflake(uid, "user_ids[]") {
                return err_result(e);
            }
        }
        if let Some(secs) = params.delete_message_seconds {
            if secs > 604_800 {
                return err_result(DiscordError::Validation(
                    "delete_message_seconds must be between 0 and 604800 (7 days).".into(),
                ));
            }
        }
        let mut body = Map::new();
        body.insert("user_ids".into(), json!(params.user_ids));
        insert_opt(&mut body, "delete_message_seconds", params.delete_message_seconds);
        let path = format!("/guilds/{}/bulk-ban", params.guild_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Preview (mode='preview') or execute (mode='execute') pruning of inactive members in a guild. Requires MANAGE_GUILD + KICK_MEMBERS.")]
    async fn prune_members(
        &self,
        Parameters(params): Parameters<PruneMembersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let days = params.days.unwrap_or(7).clamp(1, 30);
        let path = format!("/guilds/{}/prune", params.guild_id);
        match params.mode.to_ascii_lowercase().as_str() {
            "preview" => {
                let mut query = vec![("days".into(), days.to_string())];
                if let Some(roles) = params.include_roles {
                    if !roles.is_empty() {
                        query.push(("include_roles".into(), roles.join(",")));
                    }
                }
                to_tool_result(self.client.get(&path, Some(&query)).await)
            }
            "execute" => {
                let mut body = Map::new();
                body.insert("days".into(), json!(days));
                body.insert(
                    "compute_prune_count".into(),
                    json!(params.compute_prune_count.unwrap_or(true)),
                );
                insert_opt(&mut body, "include_roles", params.include_roles);
                to_tool_result(
                    self.client
                        .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid mode '{other}'. Expected 'preview' or 'execute'."
            ))),
        }
    }
}
