use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::client::DiscordClient;
use crate::error::DiscordError;
use crate::permissions::parse_permissions_spec;
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListGuildChannelsParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChannelIdParams {
    #[schemars(description = "Snowflake ID of the channel or thread.")]
    pub channel_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteChannelParams {
    #[schemars(description = "Snowflake ID of the channel or thread to delete. Requires MANAGE_CHANNELS (or MANAGE_THREADS for threads).")]
    pub channel_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateChannelParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_CHANNELS.")]
    pub guild_id: String,
    #[schemars(description = "Channel name (1-100 characters).")]
    pub name: String,
    #[schemars(description = "Channel type: 0=GUILD_TEXT (default), 2=GUILD_VOICE, 4=GUILD_CATEGORY, 5=GUILD_ANNOUNCEMENT, 13=GUILD_STAGE_VOICE, 15=GUILD_FORUM, 16=GUILD_MEDIA.")]
    pub channel_type: Option<u8>,
    #[schemars(description = "Channel topic (0-1024 chars; 0-4096 for Forum/Media).")]
    pub topic: Option<String>,
    #[schemars(description = "Snowflake ID of the parent category channel.")]
    pub parent_id: Option<String>,
    #[schemars(description = "Sorting position.")]
    pub position: Option<i32>,
    #[schemars(description = "Whether the channel is age-restricted (NSFW).")]
    pub nsfw: Option<bool>,
    #[schemars(description = "Slowmode delay in seconds (0-21600).")]
    pub rate_limit_per_user: Option<u32>,
    #[schemars(description = "Voice/Stage bitrate in bits (8000-96000+).")]
    pub bitrate: Option<u32>,
    #[schemars(description = "Voice/Stage user limit (0 = unlimited, up to 99 for voice / 10000 for stage).")]
    pub user_limit: Option<u32>,
    #[schemars(description = "Default auto-archive duration in minutes for new threads (60, 1440, 4320, 10080).")]
    pub default_auto_archive_duration: Option<u32>,
    #[schemars(description = "Optional permission_overwrites array ([{id, type: 0|1, allow, deny}]).")]
    pub permission_overwrites: Option<Vec<Value>>,
    #[schemars(description = "Optional Forum/Media available_tags array.")]
    pub available_tags: Option<Vec<Value>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyChannelParams {
    #[schemars(description = "Snowflake ID of the channel or thread to modify.")]
    pub channel_id: String,
    #[schemars(description = "New channel/thread name (1-100 characters).")]
    pub name: Option<String>,
    #[schemars(description = "Convert channel type (only between 0=GUILD_TEXT and 5=GUILD_ANNOUNCEMENT).")]
    pub channel_type: Option<u8>,
    #[schemars(description = "New topic.")]
    pub topic: Option<String>,
    #[schemars(description = "New sorting position.")]
    pub position: Option<i32>,
    #[schemars(description = "New parent category snowflake ID (or empty string to remove from category).")]
    pub parent_id: Option<String>,
    #[schemars(description = "Whether the channel is NSFW.")]
    pub nsfw: Option<bool>,
    #[schemars(description = "Slowmode in seconds (0-21600).")]
    pub rate_limit_per_user: Option<u32>,
    #[schemars(description = "Voice bitrate in bits.")]
    pub bitrate: Option<u32>,
    #[schemars(description = "Voice user limit.")]
    pub user_limit: Option<u32>,
    #[schemars(description = "Replace permission_overwrites array.")]
    pub permission_overwrites: Option<Vec<Value>>,
    #[schemars(description = "Default auto-archive duration in minutes (60, 1440, 4320, 10080).")]
    pub default_auto_archive_duration: Option<u32>,
    #[schemars(description = "Thread-only: whether the thread is archived.")]
    pub archived: Option<bool>,
    #[schemars(description = "Thread-only: whether the thread is locked (requires MANAGE_THREADS).")]
    pub locked: Option<bool>,
    #[schemars(description = "Thread-only: whether non-moderators can add other non-moderators to a private thread.")]
    pub invitable: Option<bool>,
    #[schemars(description = "Thread-only: auto archive duration in minutes (60, 1440, 4320, 10080).")]
    pub auto_archive_duration: Option<u32>,
    #[schemars(description = "Forum/Media-only: available_tags array.")]
    pub available_tags: Option<Vec<Value>>,
    #[schemars(description = "Forum post-only: applied_tags snowflake ID array.")]
    pub applied_tags: Option<Vec<String>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct ChannelPositionItem {
    #[schemars(description = "Channel snowflake ID.")]
    pub id: String,
    #[schemars(description = "New sorting position.")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<i32>,
    #[schemars(description = "Sync permission overwrites with new parent category.")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock_permissions: Option<bool>,
    #[schemars(description = "New parent category snowflake ID (or empty string to remove from category). Note: Discord allows changing parent_id on at most one channel per call.")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyChannelPositionsParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_CHANNELS.")]
    pub guild_id: String,
    #[schemars(description = "Array of channel position updates.")]
    pub positions: Vec<ChannelPositionItem>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditChannelPermissionParams {
    #[schemars(description = "Snowflake ID of the channel. Requires MANAGE_ROLES.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the role or user.")]
    pub overwrite_id: String,
    #[schemars(description = "Target type: 0 = role, 1 = member.")]
    pub target_type: u8,
    #[schemars(description = "Allowed permissions: either decimal bitfield string or comma-separated names (e.g. 'VIEW_CHANNEL,SEND_MESSAGES').")]
    pub allow: Option<String>,
    #[schemars(description = "Denied permissions: either decimal bitfield string or comma-separated names (e.g. 'SEND_MESSAGES').")]
    pub deny: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteChannelPermissionParams {
    #[schemars(description = "Snowflake ID of the channel. Requires MANAGE_ROLES.")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the role or user overwrite to remove.")]
    pub overwrite_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FollowAnnouncementParams {
    #[schemars(description = "Snowflake ID of the source Announcement channel (type 5).")]
    pub channel_id: String,
    #[schemars(description = "Snowflake ID of the target text channel where crossposted messages will be delivered. Requires MANAGE_WEBHOOKS in target channel.")]
    pub webhook_channel_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[tool_router(router = channel_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List all channels (categories, text, voice, announcement, stage, forum, media) in a guild. Does not include threads (use list_active_guild_threads for threads).")]
    async fn list_guild_channels(
        &self,
        Parameters(params): Parameters<ListGuildChannelsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/channels", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Get details of a specific channel or thread by channel_id.")]
    async fn get_channel(
        &self,
        Parameters(params): Parameters<ChannelIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let path = format!("/channels/{}", params.channel_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create a new channel (text, voice, category, announcement, stage, forum, or media) in a guild. Requires MANAGE_CHANNELS.")]
    async fn create_channel(
        &self,
        Parameters(params): Parameters<CreateChannelParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Some(ref pid) = params.parent_id {
            if let Err(e) = DiscordClient::validate_snowflake(pid, "parent_id") {
                return err_result(e);
            }
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        insert_opt(&mut body, "type", params.channel_type);
        insert_opt(&mut body, "topic", params.topic);
        insert_opt(&mut body, "parent_id", params.parent_id);
        insert_opt(&mut body, "position", params.position);
        insert_opt(&mut body, "nsfw", params.nsfw);
        insert_opt(&mut body, "rate_limit_per_user", params.rate_limit_per_user);
        insert_opt(&mut body, "bitrate", params.bitrate);
        insert_opt(&mut body, "user_limit", params.user_limit);
        insert_opt(
            &mut body,
            "default_auto_archive_duration",
            params.default_auto_archive_duration,
        );
        insert_opt(&mut body, "permission_overwrites", params.permission_overwrites);
        insert_opt(&mut body, "available_tags", params.available_tags);

        let path = format!("/guilds/{}/channels", params.guild_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Modify a channel's or thread's settings (name, topic, parent category, slowmode, NSFW, voice settings, forum tags, or thread archived/locked state).")]
    async fn modify_channel(
        &self,
        Parameters(params): Parameters<ModifyChannelParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        insert_opt(&mut body, "type", params.channel_type);
        insert_opt(&mut body, "topic", params.topic);
        insert_opt(&mut body, "position", params.position);
        if let Some(pid) = params.parent_id {
            if pid.is_empty() {
                body.insert("parent_id".into(), Value::Null);
            } else {
                if let Err(e) = DiscordClient::validate_snowflake(&pid, "parent_id") {
                    return err_result(e);
                }
                body.insert("parent_id".into(), Value::String(pid));
            }
        }
        insert_opt(&mut body, "nsfw", params.nsfw);
        insert_opt(&mut body, "rate_limit_per_user", params.rate_limit_per_user);
        insert_opt(&mut body, "bitrate", params.bitrate);
        insert_opt(&mut body, "user_limit", params.user_limit);
        insert_opt(&mut body, "permission_overwrites", params.permission_overwrites);
        insert_opt(
            &mut body,
            "default_auto_archive_duration",
            params.default_auto_archive_duration,
        );
        insert_opt(&mut body, "archived", params.archived);
        insert_opt(&mut body, "locked", params.locked);
        insert_opt(&mut body, "invitable", params.invitable);
        insert_opt(&mut body, "auto_archive_duration", params.auto_archive_duration);
        insert_opt(&mut body, "available_tags", params.available_tags);
        insert_opt(&mut body, "applied_tags", params.applied_tags);

        let path = format!("/channels/{}", params.channel_id);
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Permanently delete a guild channel or thread (or close a DM channel). Cannot be undone.")]
    async fn delete_channel(
        &self,
        Parameters(params): Parameters<DeleteChannelParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        let path = format!("/channels/{}", params.channel_id);
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Batch reorder channels and/or move channels between parent categories in a guild. Requires MANAGE_CHANNELS.")]
    async fn modify_channel_positions(
        &self,
        Parameters(params): Parameters<ModifyChannelPositionsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut serialized = Vec::with_capacity(params.positions.len());
        for item in &params.positions {
            if let Err(e) = DiscordClient::validate_snowflake(&item.id, "positions[].id") {
                return err_result(e);
            }
            let mut obj = Map::new();
            obj.insert("id".into(), Value::String(item.id.clone()));
            insert_opt(&mut obj, "position", item.position);
            insert_opt(&mut obj, "lock_permissions", item.lock_permissions);
            if let Some(ref pid) = item.parent_id {
                if pid.is_empty() {
                    obj.insert("parent_id".into(), Value::Null);
                } else {
                    if let Err(e) = DiscordClient::validate_snowflake(pid, "positions[].parent_id") {
                        return err_result(e);
                    }
                    obj.insert("parent_id".into(), Value::String(pid.clone()));
                }
            }
            serialized.push(Value::Object(obj));
        }
        let payload = Value::Array(serialized);
        let path = format!("/guilds/{}/channels", params.guild_id);
        to_tool_result(self.client.patch(&path, &payload, None).await)
    }

    #[tool(description = "Create or update a permission overwrite for a role (target_type=0) or member (target_type=1) on a channel. Accepts decimal bitfields OR comma-separated permission names (e.g. 'VIEW_CHANNEL,SEND_MESSAGES'). Requires MANAGE_ROLES.")]
    async fn edit_channel_permission(
        &self,
        Parameters(params): Parameters<EditChannelPermissionParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.overwrite_id, "overwrite_id") {
            return err_result(e);
        }
        if params.target_type > 1 {
            return err_result(DiscordError::Validation(
                "target_type must be 0 (role) or 1 (member).".into(),
            ));
        }
        let allow = match params.allow.as_deref() {
            Some(s) => match parse_permissions_spec(s) {
                Ok(v) => Some(v),
                Err(e) => return err_result(e),
            },
            None => None,
        };
        let deny = match params.deny.as_deref() {
            Some(s) => match parse_permissions_spec(s) {
                Ok(v) => Some(v),
                Err(e) => return err_result(e),
            },
            None => None,
        };
        let mut body = Map::new();
        body.insert("type".into(), json!(params.target_type));
        insert_opt(&mut body, "allow", allow);
        insert_opt(&mut body, "deny", deny);

        let path = format!(
            "/channels/{}/permissions/{}",
            params.channel_id, params.overwrite_id
        );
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

    #[tool(description = "Delete a role or member permission overwrite from a channel. Requires MANAGE_ROLES.")]
    async fn delete_channel_permission(
        &self,
        Parameters(params): Parameters<DeleteChannelPermissionParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.overwrite_id, "overwrite_id") {
            return err_result(e);
        }
        let path = format!(
            "/channels/{}/permissions/{}",
            params.channel_id, params.overwrite_id
        );
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Follow an Announcement channel so its published messages are crossposted into a target text channel. Requires MANAGE_WEBHOOKS in the target channel.")]
    async fn follow_announcement_channel(
        &self,
        Parameters(params): Parameters<FollowAnnouncementParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        if let Err(e) =
            DiscordClient::validate_snowflake(&params.webhook_channel_id, "webhook_channel_id")
        {
            return err_result(e);
        }
        let body = json!({ "webhook_channel_id": params.webhook_channel_id });
        let path = format!("/channels/{}/followers", params.channel_id);
        to_tool_result(
            self.client
                .post(&path, Some(&body), params.audit_log_reason.as_deref())
                .await,
        )
    }
}
