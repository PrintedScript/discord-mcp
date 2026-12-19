use reqwest::Method;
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
use crate::tools::{
    FileAttachmentInput, build_discord_multipart, err_result, insert_opt, to_tool_result,
};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StartThreadFromMessageParams {
    #[schemars(description = "Snowflake ID of the parent text/announcement channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the message to attach the thread to.")]
    pub message_id: String,
    #[schemars(description = "Thread name (1-100 characters).")]
    pub name: String,
    #[schemars(description = "Auto-archive duration in minutes: 60, 1440, 4320, or 10080.")]
    pub auto_archive_duration: Option<u32>,
    #[schemars(description = "Slowmode in seconds (0-21600).")]
    pub rate_limit_per_user: Option<u32>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StartThreadParams {
    #[schemars(description = "Snowflake ID of the parent text, announcement, forum, or media channel.")]
    pub channel_id: String,
    #[schemars(description = "Thread or forum post title (1-100 characters).")]
    pub name: String,
    #[schemars(description = "Thread type for text channels: 11=PUBLIC_THREAD, 12=PRIVATE_THREAD, 10=ANNOUNCEMENT_THREAD. Omit for Forum/Media posts.")]
    pub thread_type: Option<u8>,
    #[schemars(description = "Auto-archive duration in minutes: 60, 1440, 4320, or 10080.")]
    pub auto_archive_duration: Option<u32>,
    #[schemars(description = "For private threads: whether non-moderators can invite others.")]
    pub invitable: Option<bool>,
    #[schemars(description = "Slowmode in seconds (0-21600).")]
    pub rate_limit_per_user: Option<u32>,
    #[schemars(description = "REQUIRED for Forum/Media channels: initial message object ({content?, embeds?, allowed_mentions?, components?, sticker_ids?, flags?}).")]
    pub message: Option<Value>,
    #[schemars(description = "Forum/Media-only: array of tag snowflake IDs to apply to the post.")]
    pub applied_tags: Option<Vec<String>>,
    #[schemars(description = "Forum/Media-only: optional up to 10 file attachments to include with the initial post via multipart/form-data.")]
    pub files: Option<Vec<FileAttachmentInput>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListActiveThreadsParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArchivedThreadsParams {
    #[schemars(description = "Snowflake ID of the parent channel.")]
    pub channel_id: String,
    #[schemars(description = "Scope: 'public' (default), 'private' (requires MANAGE_THREADS), or 'joined_private'.")]
    pub scope: Option<String>,
    #[schemars(description = "ISO8601 timestamp (or snowflake for joined_private) to paginate before.")]
    pub before: Option<String>,
    #[schemars(description = "Max threads to return.")]
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageThreadMembershipParams {
    #[schemars(description = "Snowflake ID of the thread.")]
    pub thread_id: String,
    #[schemars(description = "Action: 'join' (bot joins), 'leave' (bot leaves), 'add_member', or 'remove_member'.")]
    pub action: String,
    #[schemars(description = "Target user_id (required for 'add_member' and 'remove_member').")]
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListThreadMembersParams {
    #[schemars(description = "Snowflake ID of the thread.")]
    pub thread_id: String,
    #[schemars(description = "Include guild member object for each thread member.")]
    pub with_member: Option<bool>,
    #[schemars(description = "Get thread members after this user ID.")]
    pub after: Option<String>,
    #[schemars(description = "Max members to return (1-100, default 100).")]
    pub limit: Option<u32>,
}

#[tool_router(router = thread_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Start a new public or announcement thread attached to an existing message.")]
    async fn start_thread_from_message(
        &self,
        Parameters(params): Parameters<StartThreadFromMessageParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        insert_opt(
            &mut body,
            "auto_archive_duration",
            params.auto_archive_duration,
        );
        insert_opt(&mut body, "rate_limit_per_user", params.rate_limit_per_user);

        let path = format!(
            "/channels/{}/messages/{}/threads",
            params.channel_id, params.message_id
        );
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Start a standalone thread in a text channel (public or private) OR create a new post in a Forum/Media channel (by supplying the 'message' object and optional 'applied_tags').")]
    async fn start_thread_without_message(
        &self,
        Parameters(params): Parameters<StartThreadParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        insert_opt(&mut body, "type", params.thread_type);
        insert_opt(
            &mut body,
            "auto_archive_duration",
            params.auto_archive_duration,
        );
        insert_opt(&mut body, "invitable", params.invitable);
        insert_opt(&mut body, "rate_limit_per_user", params.rate_limit_per_user);
        insert_opt(&mut body, "message", params.message);
        insert_opt(&mut body, "applied_tags", params.applied_tags);

        let path = format!("/channels/{}/threads", params.channel_id);
        if let Some(files) = params.files {
            if !files.is_empty() {
                let form = match build_discord_multipart(body, files, Some("message")).await {
                    Ok(f) => f,
                    Err(e) => return err_result(e),
                };
                return to_tool_result(
                    self.client
                        .request_multipart(
                            Method::POST,
                            &path,
                            None,
                            form,
                            params.audit_log_reason.as_deref(),
                            true,
                        )
                        .await,
                );
            }
        }
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "List all active public and private threads across an entire guild.")]
    async fn list_active_guild_threads(
        &self,
        Parameters(params): Parameters<ListActiveThreadsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/threads/active", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "List archived threads in a channel (scope: 'public', 'private', or 'joined_private').")]
    async fn list_archived_threads(
        &self,
        Parameters(params): Parameters<ListArchivedThreadsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let scope = params.scope.as_deref().unwrap_or("public").to_ascii_lowercase();
        let path = match scope.as_str() {
            "public" => format!("/channels/{}/threads/archived/public", params.channel_id),
            "private" => format!("/channels/{}/threads/archived/private", params.channel_id),
            "joined_private" => format!(
                "/channels/{}/users/@me/threads/archived/private",
                params.channel_id
            ),
            other => {
                return err_result(DiscordError::Validation(format!(
                    "Invalid scope '{other}'. Expected 'public', 'private', or 'joined_private'."
                )));
            }
        };
        let mut query = Vec::new();
        if let Some(before) = params.before {
            query.push(("before".into(), before));
        }
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 100).to_string()));
        }
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Manage membership in a thread: 'join', 'leave', 'add_member', or 'remove_member'.")]
    async fn manage_thread_membership(
        &self,
        Parameters(params): Parameters<ManageThreadMembershipParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.thread_id, "thread_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "join" => {
                let path = format!("/channels/{}/thread-members/@me", params.thread_id);
                to_tool_result(self.client.put(&path, None, None).await)
            }
            "leave" => {
                let path = format!("/channels/{}/thread-members/@me", params.thread_id);
                to_tool_result(self.client.delete(&path, None).await)
            }
            "add_member" => {
                let uid = match params.user_id {
                    Some(u) => u,
                    None => {
                        return err_result(DiscordError::Validation(
                            "user_id is required when action='add_member'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&uid, "user_id") {
                    return err_result(e);
                }
                let path = format!("/channels/{}/thread-members/{uid}", params.thread_id);
                to_tool_result(self.client.put(&path, None, None).await)
            }
            "remove_member" => {
                let uid = match params.user_id {
                    Some(u) => u,
                    None => {
                        return err_result(DiscordError::Validation(
                            "user_id is required when action='remove_member'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&uid, "user_id") {
                    return err_result(e);
                }
                let path = format!("/channels/{}/thread-members/{uid}", params.thread_id);
                to_tool_result(self.client.delete(&path, None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'join', 'leave', 'add_member', or 'remove_member'."
            ))),
        }
    }

    #[tool(description = "List members of a thread (requires Server Members privileged intent if listing non-joined members).")]
    async fn list_thread_members(
        &self,
        Parameters(params): Parameters<ListThreadMembersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.thread_id, "thread_id") {
            return err_result(e);
        }
        let mut query = Vec::new();
        if let Some(wm) = params.with_member {
            query.push(("with_member".into(), wm.to_string()));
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
        let path = format!("/channels/{}/thread-members", params.thread_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }
}
