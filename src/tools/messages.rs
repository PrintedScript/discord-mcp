use reqwest::Method;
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
use crate::tools::{
    FileAttachmentInput, build_discord_multipart, err_result, insert_opt, ok_json, to_tool_result,
};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListMessagesParams {
    #[schemars(description = "Snowflake ID of the channel or thread. Requires VIEW_CHANNEL + READ_MESSAGE_HISTORY. Note: reading other users' text in guilds requires the Message Content privileged intent.")]
    pub channel_id: String,
    #[schemars(description = "Max messages to return (1-100, default 50).")]
    pub limit: Option<u32>,
    #[schemars(description = "Get messages before this message ID (mutually exclusive with after/around).")]
    pub before: Option<String>,
    #[schemars(description = "Get messages after this message ID (mutually exclusive with before/around).")]
    pub after: Option<String>,
    #[schemars(description = "Get messages around this message ID (mutually exclusive with before/after).")]
    pub around: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MessageRefParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the message.")]
    pub message_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SendMessageParams {
    #[schemars(description = "Snowflake ID of the channel or thread.")]
    pub channel_id: String,
    #[schemars(description = "Message text content (up to 2000 characters).")]
    pub content: Option<String>,
    #[schemars(description = "Up to 10 rich Discord Embed objects.")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "Message components array (Action Rows, Buttons, Select Menus).")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "Optional message_id in this channel to reply to.")]
    pub reply_to_message_id: Option<String>,
    #[schemars(description = "Whether the message is Text-to-Speech.")]
    pub tts: Option<bool>,
    #[schemars(description = "Allowed mentions object ({parse?, roles?, users?, replied_user?}) to control pings.")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "Up to 3 guild sticker snowflake IDs.")]
    pub sticker_ids: Option<Vec<String>>,
    #[schemars(description = "Native Discord Poll creation object ({question: {text}, answers: [{poll_media: {text, emoji?}}], duration?, allow_multiselect?}). Requires SEND_POLLS.")]
    pub poll: Option<Value>,
    #[schemars(description = "Message flags bitfield (e.g. 4 = SUPPRESS_EMBEDS, 4096 = SUPPRESS_NOTIFICATIONS, 32768 = IS_COMPONENTS_V2).")]
    pub flags: Option<u32>,
    #[schemars(description = "Up to 10 file attachments to upload via multipart/form-data (each with filename + one of file_path, content_base64, or content_text). Reference in embeds or Components v2 as 'attachment://<filename>'.")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditMessageParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the bot's OWN message (bots cannot edit other users' messages).")]
    pub message_id: String,
    #[schemars(description = "Updated message text content (up to 2000 characters).")]
    pub content: Option<String>,
    #[schemars(description = "Updated embeds array.")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "Updated components array.")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "Allowed mentions object.")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "Updated message flags bitfield (e.g. 4 = SUPPRESS_EMBEDS, 32768 = IS_COMPONENTS_V2). Note: IS_COMPONENTS_V2 cannot be removed once set.")]
    pub flags: Option<u32>,
    #[schemars(description = "Existing attachments to retain (e.g. [{'id': '<attachment_id>'}]) or [] to clear existing attachments.")]
    pub attachments: Option<Vec<Value>>,
    #[schemars(description = "Optional new file attachments to upload and append to the message.")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteMessageParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the message to delete. Requires MANAGE_MESSAGES for other users' messages.")]
    pub message_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BulkDeleteMessagesParams {
    #[schemars(description = "Snowflake ID of the guild channel. Requires MANAGE_MESSAGES.")]
    pub channel_id: String,
    #[schemars(description = "2 to 100 unique message snowflake IDs. All messages MUST be younger than 14 days unless filter_old=true.")]
    pub message_ids: Vec<String>,
    #[schemars(description = "If true, automatically skips messages older than 14 days instead of failing, and reports skipped IDs (default false).")]
    pub filter_old: Option<bool>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PinMessageParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the message.")]
    pub message_id: String,
    #[schemars(description = "Action: 'pin' or 'unpin'. Requires PIN_MESSAGES permission (split from MANAGE_MESSAGES on Jan 12, 2026).")]
    pub action: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListPinnedMessagesParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageReactionParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the message.")]
    pub message_id: String,
    #[schemars(description = "Action: 'add' (bot reacts), 'remove_own', 'remove_user' (requires MANAGE_MESSAGES), 'clear_emoji' (requires MANAGE_MESSAGES), or 'clear_all' (requires MANAGE_MESSAGES).")]
    pub action: String,
    #[schemars(description = "Unicode emoji (e.g. '👍') or custom emoji 'name:id'. Required for all actions except 'clear_all'.")]
    pub emoji: Option<String>,
    #[schemars(description = "Target user_id. Required when action='remove_user'.")]
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetReactionsParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the message.")]
    pub message_id: String,
    #[schemars(description = "Unicode emoji (e.g. '👍') or custom emoji 'name:id'.")]
    pub emoji: String,
    #[schemars(description = "Get users after this user ID.")]
    pub after: Option<String>,
    #[schemars(description = "Max users to return (1-100, default 25).")]
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TriggerTypingParams {
    #[schemars(description = "Snowflake ID of the channel to show a typing indicator in (~10s).")]
    pub channel_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetPollAnswerVotersParams {
    #[schemars(description = "Snowflake ID of the channel.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the poll message.")]
    pub message_id: String,
    #[schemars(description = "Numeric answer_id from the poll object (1-based).")]
    pub answer_id: u32,
    #[schemars(description = "Get voters after this user ID.")]
    pub after: Option<String>,
    #[schemars(description = "Max voters to return (1-100, default 25).")]
    pub limit: Option<u32>,
}

#[tool_router(router = message_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Fetch recent message history from a channel or thread (up to 100 per call). Note: Discord does not provide a guild-wide search endpoint for bots; paginate this tool per channel.")]
    async fn list_messages(
        &self,
        Parameters(params): Parameters<ListMessagesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let mut query = Vec::new();
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 100).to_string()));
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
        if let Some(around) = params.around {
            if let Err(e) = DiscordClient::validate_snowflake(&around, "around") {
                return err_result(e);
            }
            query.push(("around".into(), around));
        }
        let path = format!("/channels/{}/messages", params.channel_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Fetch a single message by channel_id and message_id.")]
    async fn get_message(
        &self,
        Parameters(params): Parameters<MessageRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let path = format!("/channels/{}/messages/{}", params.channel_id, params.message_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Send a message to a channel, thread, or DM. Supports text, rich embeds, Components v1 & v2 (flags=32768), file attachments (file_path, content_base64, or content_text), replies, stickers, and native Discord Polls.")]
    async fn send_message(
        &self,
        Parameters(params): Parameters<SendMessageParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let has_files = params.files.as_ref().is_some_and(|f| !f.is_empty());
        if params.content.is_none()
            && params.embeds.is_none()
            && params.components.is_none()
            && params.sticker_ids.is_none()
            && params.poll.is_none()
            && !has_files
        {
            return err_result(DiscordError::Validation(
                "Cannot send an empty message: provide at least one of content, embeds, components, files, sticker_ids, or poll.".into(),
            ));
        }
        let mut body = Map::new();
        insert_opt(&mut body, "content", params.content);
        insert_opt(&mut body, "embeds", params.embeds);
        insert_opt(&mut body, "components", params.components);
        insert_opt(&mut body, "tts", params.tts);
        insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
        insert_opt(&mut body, "sticker_ids", params.sticker_ids);
        insert_opt(&mut body, "poll", params.poll);
        insert_opt(&mut body, "flags", params.flags);
        if let Some(reply_id) = params.reply_to_message_id {
            if let Err(e) = DiscordClient::validate_snowflake(&reply_id, "reply_to_message_id") {
                return err_result(e);
            }
            body.insert(
                "message_reference".into(),
                json!({ "message_id": reply_id, "fail_if_not_exists": false }),
            );
        }
        let path = format!("/channels/{}/messages", params.channel_id);
        if let Some(files) = params.files {
            if !files.is_empty() {
                let form = match build_discord_multipart(body, files, None).await {
                    Ok(f) => f,
                    Err(e) => return err_result(e),
                };
                return to_tool_result(
                    self.client
                        .request_multipart(Method::POST, &path, None, form, None, true)
                        .await,
                );
            }
        }
        to_tool_result(self.client.post(&path, Some(&Value::Object(body)), None).await)
    }

    #[tool(description = "Edit a message previously sent by the bot (including updating/replacing attachments or uploading new files). Note: Discord bots can ONLY edit their own messages.")]
    async fn edit_message(
        &self,
        Parameters(params): Parameters<EditMessageParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "content", params.content);
        insert_opt(&mut body, "embeds", params.embeds);
        insert_opt(&mut body, "components", params.components);
        insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
        insert_opt(&mut body, "flags", params.flags);
        insert_opt(&mut body, "attachments", params.attachments);

        let path = format!("/channels/{}/messages/{}", params.channel_id, params.message_id);
        if let Some(files) = params.files {
            if !files.is_empty() {
                let form = match build_discord_multipart(body, files, None).await {
                    Ok(f) => f,
                    Err(e) => return err_result(e),
                };
                return to_tool_result(
                    self.client
                        .request_multipart(Method::PATCH, &path, None, form, None, true)
                        .await,
                );
            }
        }
        to_tool_result(self.client.patch(&path, &Value::Object(body), None).await)
    }

    #[tool(description = "Delete a single message from a channel. Deleting other users' messages requires MANAGE_MESSAGES.")]
    async fn delete_message(
        &self,
        Parameters(params): Parameters<DeleteMessageParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let path = format!("/channels/{}/messages/{}", params.channel_id, params.message_id);
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Bulk-delete 2 to 100 messages younger than 14 days in a guild channel. Validates Snowflake age locally; pass filter_old=true to skip older messages cleanly. Requires MANAGE_MESSAGES.")]
    async fn bulk_delete_messages(
        &self,
        Parameters(params): Parameters<BulkDeleteMessagesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let filter_old = params.filter_old.unwrap_or(false);
        let mut eligible = Vec::new();
        let mut skipped_old = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for id in params.message_ids {
            let sf = match DiscordClient::validate_snowflake(&id, "message_ids[]") {
                Ok(v) => v,
                Err(e) => return err_result(e),
            };
            if !seen.insert(sf) {
                continue;
            }
            if DiscordClient::is_within_14_days(sf) {
                eligible.push(id);
            } else if filter_old {
                skipped_old.push(id);
            } else {
                return err_result(DiscordError::Validation(format!(
                    "Message '{id}' is older than 14 days and cannot be bulk-deleted by Discord's API. Re-run with filter_old=true to skip older messages, or delete older messages individually with delete_message."
                )));
            }
        }

        if eligible.len() > 100 {
            return err_result(DiscordError::Validation(format!(
                "Discord bulk-delete allows at most 100 messages per call (received {}).",
                eligible.len()
            )));
        }
        if eligible.is_empty() {
            return ok_json(&json!({
                "ok": true,
                "deleted_count": 0,
                "skipped_older_than_14_days": skipped_old
            }));
        }
        if eligible.len() == 1 {
            // Discord bulk-delete rejects arrays of length 1; transparently use single delete
            let single_id = &eligible[0];
            let path = format!("/channels/{}/messages/{single_id}", params.channel_id);
            return match self
                .client
                .delete(&path, params.audit_log_reason.as_deref())
                .await
            {
                Ok(_) => ok_json(&json!({
                    "ok": true,
                    "deleted_count": 1,
                    "method": "single_delete_fallback",
                    "skipped_older_than_14_days": skipped_old
                })),
                Err(e) => err_result(e),
            };
        }

        let body = json!({ "messages": eligible });
        let path = format!("/channels/{}/messages/bulk-delete", params.channel_id);
        match self
            .client
            .post(&path, Some(&body), params.audit_log_reason.as_deref())
            .await
        {
            Ok(_) => ok_json(&json!({
                "ok": true,
                "deleted_count": eligible.len(),
                "skipped_older_than_14_days": skipped_old
            })),
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "Crosspost (publish) a message in an Announcement channel to all following channels. Requires SEND_MESSAGES (own message) or MANAGE_MESSAGES.")]
    async fn crosspost_message(
        &self,
        Parameters(params): Parameters<MessageRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let path = format!(
            "/channels/{}/messages/{}/crosspost",
            params.channel_id, params.message_id
        );
        to_tool_result(self.client.post(&path, None, None).await)
    }

    #[tool(description = "List all pinned messages in a channel.")]
    async fn list_pinned_messages(
        &self,
        Parameters(params): Parameters<ListPinnedMessagesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let path = format!("/channels/{}/pins", params.channel_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Pin or unpin a message in a channel. Requires PIN_MESSAGES permission (split from MANAGE_MESSAGES on Jan 12, 2026). Max 50 pins per channel.")]
    async fn pin_or_unpin_message(
        &self,
        Parameters(params): Parameters<PinMessageParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let path = format!(
            "/channels/{}/messages/pins/{}",
            params.channel_id, params.message_id
        );
        match params.action.to_ascii_lowercase().as_str() {
            "pin" => to_tool_result(
                self.client
                    .put(&path, None, params.audit_log_reason.as_deref())
                    .await,
            ),
            "unpin" => to_tool_result(
                self.client
                    .delete(&path, params.audit_log_reason.as_deref())
                    .await,
            ),
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'pin' or 'unpin'."
            ))),
        }
    }

    #[tool(description = "Add, remove, or clear emoji reactions on a message (actions: 'add', 'remove_own', 'remove_user', 'clear_emoji', 'clear_all').")]
    async fn manage_reaction(
        &self,
        Parameters(params): Parameters<ManageReactionParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let action = params.action.to_ascii_lowercase();
        if action == "clear_all" {
            let path = format!(
                "/channels/{}/messages/{}/reactions",
                params.channel_id, params.message_id
            );
            return to_tool_result(self.client.delete(&path, None).await);
        }

        let raw_emoji = match params.emoji {
            Some(e) => e,
            None => {
                return err_result(DiscordError::Validation(
                    "emoji is required for this reaction action.".into(),
                ));
            }
        };
        let encoded_emoji = match DiscordClient::encode_emoji(&raw_emoji) {
            Ok(e) => e,
            Err(e) => return err_result(e),
        };

        match action.as_str() {
            "add" => {
                let path = format!(
                    "/channels/{}/messages/{}/reactions/{encoded_emoji}/@me",
                    params.channel_id, params.message_id
                );
                to_tool_result(self.client.put(&path, None, None).await)
            }
            "remove_own" => {
                let path = format!(
                    "/channels/{}/messages/{}/reactions/{encoded_emoji}/@me",
                    params.channel_id, params.message_id
                );
                to_tool_result(self.client.delete(&path, None).await)
            }
            "remove_user" => {
                let uid = match params.user_id {
                    Some(u) => u,
                    None => {
                        return err_result(DiscordError::Validation(
                            "user_id is required when action='remove_user'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&uid, "user_id") {
                    return err_result(e);
                }
                let path = format!(
                    "/channels/{}/messages/{}/reactions/{encoded_emoji}/{uid}",
                    params.channel_id, params.message_id
                );
                to_tool_result(self.client.delete(&path, None).await)
            }
            "clear_emoji" => {
                let path = format!(
                    "/channels/{}/messages/{}/reactions/{encoded_emoji}",
                    params.channel_id, params.message_id
                );
                to_tool_result(self.client.delete(&path, None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'add', 'remove_own', 'remove_user', 'clear_emoji', or 'clear_all'."
            ))),
        }
    }

    #[tool(description = "List users who reacted to a message with a specific emoji.")]
    async fn get_reactions(
        &self,
        Parameters(params): Parameters<GetReactionsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let encoded_emoji = match DiscordClient::encode_emoji(&params.emoji) {
            Ok(e) => e,
            Err(e) => return err_result(e),
        };
        let mut query = Vec::new();
        if let Some(after) = params.after {
            if let Err(e) = DiscordClient::validate_snowflake(&after, "after") {
                return err_result(e);
            }
            query.push(("after".into(), after));
        }
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 100).to_string()));
        }
        let path = format!(
            "/channels/{}/messages/{}/reactions/{encoded_emoji}",
            params.channel_id, params.message_id
        );
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Trigger the bot's typing indicator in a channel (lasts ~10 seconds or until a message is sent).")]
    async fn trigger_typing(
        &self,
        Parameters(params): Parameters<TriggerTypingParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let path = format!("/channels/{}/typing", params.channel_id);
        to_tool_result(self.client.post(&path, None, None).await)
    }

    #[tool(description = "List users who voted for a specific answer_id in a native Discord Poll.")]
    async fn get_poll_answer_voters(
        &self,
        Parameters(params): Parameters<GetPollAnswerVotersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let mut query = Vec::new();
        if let Some(after) = params.after {
            if let Err(e) = DiscordClient::validate_snowflake(&after, "after") {
                return err_result(e);
            }
            query.push(("after".into(), after));
        }
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 100).to_string()));
        }
        let path = format!(
            "/channels/{}/polls/{}/answers/{}",
            params.channel_id, params.message_id, params.answer_id
        );
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Immediately expire/end an active native Discord Poll authored by the bot.")]
    async fn end_poll(
        &self,
        Parameters(params): Parameters<MessageRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.message_id, "message_id") {
            return err_result(e);
        }
        let path = format!(
            "/channels/{}/polls/{}/expire",
            params.channel_id, params.message_id
        );
        to_tool_result(self.client.post(&path, None, None).await)
    }
}
