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
pub struct ListInvitesParams {
    #[schemars(description = "List all invites for this guild_id (requires MANAGE_GUILD). Mutually exclusive with channel_id.")]
    pub guild_id: Option<String>,
    #[schemars(description = "List all invites for this channel_id (requires MANAGE_CHANNELS). Mutually exclusive with guild_id.")]
    pub channel_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetInviteParams {
    #[schemars(description = "Invite code (e.g. 'discord-developers', not the full URL).")]
    pub invite_code: String,
    #[schemars(description = "Include approximate member and online counts (default true).")]
    pub with_counts: Option<bool>,
    #[schemars(description = "Include invite expiration date (default true).")]
    pub with_expiration: Option<bool>,
    #[schemars(description = "Optional guild_scheduled_event_id to include in invite response.")]
    pub guild_scheduled_event_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateInviteParams {
    #[schemars(description = "Snowflake ID of the channel to create an invite for. Requires CREATE_INSTANT_INVITE.")]
    pub channel_id: String,
    #[schemars(description = "Duration in seconds before expiry (0 = never, max 604800 = 7 days, default 86400).")]
    pub max_age: Option<u32>,
    #[schemars(description = "Max number of uses (0 = unlimited, max 100, default 0).")]
    pub max_uses: Option<u32>,
    #[schemars(description = "Whether invite only grants temporary membership (default false).")]
    pub temporary: Option<bool>,
    #[schemars(description = "If true, always create a new unique invite rather than reusing a similar existing one.")]
    pub unique: Option<bool>,
    #[schemars(description = "Optional invite target_type (1=STREAM, 2=EMBEDDED_APPLICATION).")]
    pub target_type: Option<u8>,
    #[schemars(description = "Optional target_user_id (for target_type=1).")]
    pub target_user_id: Option<String>,
    #[schemars(description = "Optional target_application_id (for target_type=2).")]
    pub target_application_id: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteInviteParams {
    #[schemars(description = "Invite code to revoke. Requires MANAGE_CHANNELS or MANAGE_GUILD.")]
    pub invite_code: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListWebhooksParams {
    #[schemars(description = "List all webhooks in this guild_id (requires MANAGE_WEBHOOKS). Mutually exclusive with channel_id.")]
    pub guild_id: Option<String>,
    #[schemars(description = "List all webhooks in this channel_id (requires MANAGE_WEBHOOKS). Mutually exclusive with guild_id.")]
    pub channel_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateWebhookParams {
    #[schemars(description = "Snowflake ID of the text/announcement/forum channel. Requires MANAGE_WEBHOOKS.")]
    pub channel_id: String,
    #[schemars(description = "Webhook display name (1-80 characters; cannot contain 'clyde' or 'discord').")]
    pub name: String,
    #[schemars(description = "Optional base64 image data URI for the webhook's default avatar.")]
    pub avatar: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyWebhookParams {
    #[schemars(description = "Snowflake ID of the webhook. Requires MANAGE_WEBHOOKS.")]
    pub webhook_id: String,
    #[schemars(description = "New webhook name.")]
    pub name: Option<String>,
    #[schemars(description = "New base64 image data URI avatar (or empty string to clear).")]
    pub avatar: Option<String>,
    #[schemars(description = "Move webhook to a different channel_id.")]
    pub channel_id: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteWebhookParams {
    #[schemars(description = "Snowflake ID of the webhook to delete. Requires MANAGE_WEBHOOKS.")]
    pub webhook_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExecuteWebhookParams {
    #[schemars(description = "Snowflake ID of the webhook.")]
    pub webhook_id: String,
    #[schemars(description = "Webhook token (returned by list_webhooks or create_webhook).")]
    pub webhook_token: String,
    #[schemars(description = "Message text content (up to 2000 characters).")]
    pub content: Option<String>,
    #[schemars(description = "Override the webhook's display username for this message.")]
    pub username: Option<String>,
    #[schemars(description = "Override the webhook's avatar URL for this message.")]
    pub avatar_url: Option<String>,
    #[schemars(description = "Up to 10 rich Embed objects.")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "Message components array (only supported for application-owned webhooks).")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "Optional thread_id to post into a thread within the webhook's parent channel.")]
    pub thread_id: Option<String>,
    #[schemars(description = "Forum/Media-only: thread_name to create a new forum post via webhook.")]
    pub thread_name: Option<String>,
    #[schemars(description = "Wait for server confirmation and return the created message object (default true).")]
    pub wait: Option<bool>,
    #[schemars(description = "Allowed mentions object.")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "Message flags bitfield (e.g. 4 = SUPPRESS_EMBEDS, 32768 = IS_COMPONENTS_V2 for application-owned webhooks).")]
    pub flags: Option<u32>,
    #[schemars(description = "Optional up to 10 file attachments to upload via multipart/form-data.")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageWebhookMessageParams {
    #[schemars(description = "Action on a webhook message: 'get', 'edit', or 'delete'.")]
    pub action: String,
    #[schemars(description = "Snowflake ID of the webhook.")]
    pub webhook_id: String,
    #[schemars(description = "Webhook token (returned by list_webhooks or create_webhook).")]
    pub webhook_token: String,
    #[schemars(description = "Snowflake ID of the message previously sent by this webhook.")]
    pub message_id: String,
    #[schemars(description = "Optional thread_id if the webhook message lives inside a thread.")]
    pub thread_id: Option<String>,
    #[schemars(description = "For action='edit': updated text content.")]
    pub content: Option<String>,
    #[schemars(description = "For action='edit': updated rich embeds array.")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "For action='edit': updated components array (application-owned webhooks).")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "For action='edit': updated message flags (e.g. 32768=IS_COMPONENTS_V2).")]
    pub flags: Option<u32>,
    #[schemars(description = "For action='edit': allowed mentions object.")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "For action='edit': native Poll object.")]
    pub poll: Option<Value>,
    #[schemars(description = "For action='edit': existing attachments to retain ([{id}]) or [] to clear.")]
    pub attachments: Option<Vec<Value>>,
    #[schemars(description = "For action='edit': optional new file attachments to upload via multipart/form-data.")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[tool_router(router = invites_webhooks_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List invite links for either an entire guild (guild_id) or a specific channel (channel_id).")]
    async fn list_invites(
        &self,
        Parameters(params): Parameters<ListInvitesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match (params.guild_id, params.channel_id) {
            (Some(gid), None) => {
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                format!("/guilds/{gid}/invites")
            }
            (None, Some(cid)) => {
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "channel_id") {
                    return err_result(e);
                }
                format!("/channels/{cid}/invites")
            }
            _ => {
                return err_result(DiscordError::Validation(
                    "Provide exactly one of guild_id or channel_id.".into(),
                ));
            }
        };
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Inspect an invite code's target guild, channel, inviter, approximate member counts, and expiration.")]
    async fn get_invite(
        &self,
        Parameters(params): Parameters<GetInviteParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let code = params.invite_code.trim();
        if code.is_empty() || code.contains('/') {
            return err_result(DiscordError::Validation(
                "Provide a valid invite code (not a full URL).".into(),
            ));
        }
        let mut query = vec![
            (
                "with_counts".into(),
                params.with_counts.unwrap_or(true).to_string(),
            ),
            (
                "with_expiration".into(),
                params.with_expiration.unwrap_or(true).to_string(),
            ),
        ];
        if let Some(eid) = params.guild_scheduled_event_id {
            if let Err(e) = DiscordClient::validate_snowflake(&eid, "guild_scheduled_event_id") {
                return err_result(e);
            }
            query.push(("guild_scheduled_event_id".into(), eid));
        }
        let path = format!("/invites/{code}");
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Create a new invite link for a channel. Requires CREATE_INSTANT_INVITE.")]
    async fn create_invite(
        &self,
        Parameters(params): Parameters<CreateInviteParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "max_age", params.max_age);
        insert_opt(&mut body, "max_uses", params.max_uses);
        insert_opt(&mut body, "temporary", params.temporary);
        insert_opt(&mut body, "unique", params.unique);
        insert_opt(&mut body, "target_type", params.target_type);
        insert_opt(&mut body, "target_user_id", params.target_user_id);
        insert_opt(
            &mut body,
            "target_application_id",
            params.target_application_id,
        );
        let path = format!("/channels/{}/invites", params.channel_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Delete (revoke) an invite by its invite code. Requires MANAGE_CHANNELS or MANAGE_GUILD.")]
    async fn delete_invite(
        &self,
        Parameters(params): Parameters<DeleteInviteParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let code = params.invite_code.trim();
        if code.is_empty() || code.contains('/') {
            return err_result(DiscordError::Validation(
                "Provide a valid invite code (not a full URL).".into(),
            ));
        }
        let path = format!("/invites/{code}");
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "List webhooks in either a guild (guild_id) or a channel (channel_id). Requires MANAGE_WEBHOOKS.")]
    async fn list_webhooks(
        &self,
        Parameters(params): Parameters<ListWebhooksParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match (params.guild_id, params.channel_id) {
            (Some(gid), None) => {
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                format!("/guilds/{gid}/webhooks")
            }
            (None, Some(cid)) => {
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "channel_id") {
                    return err_result(e);
                }
                format!("/channels/{cid}/webhooks")
            }
            _ => {
                return err_result(DiscordError::Validation(
                    "Provide exactly one of guild_id or channel_id.".into(),
                ));
            }
        };
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create a new webhook in a channel (max 15 per channel). Requires MANAGE_WEBHOOKS.")]
    async fn create_webhook(
        &self,
        Parameters(params): Parameters<CreateWebhookParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        insert_opt(&mut body, "avatar", params.avatar);
        let path = format!("/channels/{}/webhooks", params.channel_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Modify a webhook's name, avatar, or target channel. Requires MANAGE_WEBHOOKS.")]
    async fn modify_webhook(
        &self,
        Parameters(params): Parameters<ModifyWebhookParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.webhook_id, "webhook_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        if let Some(av) = params.avatar {
            body.insert(
                "avatar".into(),
                if av.is_empty() { Value::Null } else { Value::String(av) },
            );
        }
        if let Some(cid) = params.channel_id {
            if let Err(e) = DiscordClient::validate_snowflake(&cid, "channel_id") {
                return err_result(e);
            }
            body.insert("channel_id".into(), Value::String(cid));
        }
        let path = format!("/webhooks/{}", params.webhook_id);
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Permanently delete a webhook. Requires MANAGE_WEBHOOKS.")]
    async fn delete_webhook(
        &self,
        Parameters(params): Parameters<DeleteWebhookParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.webhook_id, "webhook_id") {
            return err_result(e);
        }
        let path = format!("/webhooks/{}", params.webhook_id);
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Execute a webhook to post a message (supports custom username/avatar, embeds, components, file attachments, or targeting a thread).")]
    async fn execute_webhook(
        &self,
        Parameters(params): Parameters<ExecuteWebhookParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.webhook_id, "webhook_id") {
            return err_result(e);
        }
        if params.webhook_token.trim().is_empty() {
            return err_result(DiscordError::Validation(
                "webhook_token cannot be empty.".into(),
            ));
        }
        let mut query = vec![("wait".into(), params.wait.unwrap_or(true).to_string())];
        if let Some(tid) = params.thread_id {
            if let Err(e) = DiscordClient::validate_snowflake(&tid, "thread_id") {
                return err_result(e);
            }
            query.push(("thread_id".into(), tid));
        }
        let mut body = Map::new();
        insert_opt(&mut body, "content", params.content);
        insert_opt(&mut body, "username", params.username);
        insert_opt(&mut body, "avatar_url", params.avatar_url);
        insert_opt(&mut body, "embeds", params.embeds);
        insert_opt(&mut body, "components", params.components);
        insert_opt(&mut body, "thread_name", params.thread_name);
        insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
        insert_opt(&mut body, "flags", params.flags);

        let path = format!("/webhooks/{}/{}", params.webhook_id, params.webhook_token.trim());
        if let Some(files) = params.files {
            if !files.is_empty() {
                let form = match build_discord_multipart(body, files, None).await {
                    Ok(f) => f,
                    Err(e) => return err_result(e),
                };
                return to_tool_result(
                    self.client
                        .request_multipart(Method::POST, &path, Some(&query), form, None, false)
                        .await,
                );
            }
        }
        to_tool_result(
            self.client
                .request_unauthenticated(
                    Method::POST,
                    &path,
                    Some(&query),
                    Some(&Value::Object(body)),
                )
                .await,
        )
    }

    #[tool(description = "Get, edit (including file attachments and Components v2), or delete a message previously posted by a webhook.")]
    async fn manage_webhook_message(
        &self,
        Parameters(params): Parameters<ManageWebhookMessageParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.webhook_id, "webhook_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let token = params.webhook_token.trim();
        if token.is_empty() {
            return err_result(DiscordError::Validation(
                "webhook_token cannot be empty.".into(),
            ));
        }
        let mut query = Vec::new();
        if let Some(tid) = params.thread_id {
            if let Err(e) = DiscordClient::validate_snowflake(&tid, "thread_id") {
                return err_result(e);
            }
            query.push(("thread_id".into(), tid));
        }
        let query_ref = if query.is_empty() {
            None
        } else {
            Some(query.as_slice())
        };
        let path = format!(
            "/webhooks/{}/{token}/messages/{}",
            params.webhook_id, params.message_id
        );

        match params.action.to_ascii_lowercase().as_str() {
            "get" => to_tool_result(
                self.client
                    .request_unauthenticated(Method::GET, &path, query_ref, None)
                    .await,
            ),
            "delete" => to_tool_result(
                self.client
                    .request_unauthenticated(Method::DELETE, &path, query_ref, None)
                    .await,
            ),
            "edit" => {
                let mut body = Map::new();
                insert_opt(&mut body, "content", params.content);
                insert_opt(&mut body, "embeds", params.embeds);
                insert_opt(&mut body, "components", params.components);
                insert_opt(&mut body, "flags", params.flags);
                insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
                insert_opt(&mut body, "poll", params.poll);
                insert_opt(&mut body, "attachments", params.attachments);

                if let Some(files) = params.files {
                    if !files.is_empty() {
                        let form = match build_discord_multipart(body, files, None).await {
                            Ok(f) => f,
                            Err(e) => return err_result(e),
                        };
                        return to_tool_result(
                            self.client
                                .request_multipart(
                                    Method::PATCH,
                                    &path,
                                    query_ref,
                                    form,
                                    None,
                                    false,
                                )
                                .await,
                        );
                    }
                }
                to_tool_result(
                    self.client
                        .request_unauthenticated(
                            Method::PATCH,
                            &path,
                            query_ref,
                            Some(&Value::Object(body)),
                        )
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get', 'edit', or 'delete'."
            ))),
        }
    }
}
