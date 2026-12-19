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
pub struct ListScheduledEventsParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Include interested user count per event (default true).")]
    pub with_user_count: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateScheduledEventParams {
    #[schemars(description = "Snowflake ID of the guild. Requires CREATE_EVENTS / MANAGE_EVENTS.")]
    pub guild_id: String,
    #[schemars(description = "Event name (1-100 characters).")]
    pub name: String,
    #[schemars(description = "Entity type: 1=STAGE_INSTANCE, 2=VOICE, 3=EXTERNAL.")]
    pub entity_type: u8,
    #[schemars(description = "ISO8601 start timestamp (must be in the future).")]
    pub scheduled_start_time: String,
    #[schemars(description = "ISO8601 end timestamp (REQUIRED when entity_type=3 EXTERNAL).")]
    pub scheduled_end_time: Option<String>,
    #[schemars(description = "Event description (up to 1000 characters).")]
    pub description: Option<String>,
    #[schemars(description = "Voice or Stage channel snowflake ID (REQUIRED for entity_type=1 or 2; omit for EXTERNAL).")]
    pub channel_id: Option<String>,
    #[schemars(description = "External event location string (REQUIRED when entity_type=3 EXTERNAL, 1-100 chars).")]
    pub location: Option<String>,
    #[schemars(description = "Privacy level (always 2=GUILD_ONLY).")]
    pub privacy_level: Option<u8>,
    #[schemars(description = "Optional base64 image data URI for the event cover image.")]
    pub image: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyScheduledEventParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_EVENTS.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the scheduled event.")]
    pub event_id: String,
    #[schemars(description = "Updated event name.")]
    pub name: Option<String>,
    #[schemars(description = "Updated description.")]
    pub description: Option<String>,
    #[schemars(description = "Updated entity_type (1=STAGE_INSTANCE, 2=VOICE, 3=EXTERNAL).")]
    pub entity_type: Option<u8>,
    #[schemars(description = "Updated ISO8601 start timestamp.")]
    pub scheduled_start_time: Option<String>,
    #[schemars(description = "Updated ISO8601 end timestamp.")]
    pub scheduled_end_time: Option<String>,
    #[schemars(description = "Updated channel_id (or empty string to clear when switching to EXTERNAL).")]
    pub channel_id: Option<String>,
    #[schemars(description = "Updated location (for EXTERNAL events).")]
    pub location: Option<String>,
    #[schemars(description = "Updated event status: 1=SCHEDULED, 2=ACTIVE (start event), 3=COMPLETED, 4=CANCELED.")]
    pub status: Option<u8>,
    #[schemars(description = "Updated cover image data URI.")]
    pub image: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ScheduledEventRefParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the scheduled event.")]
    pub event_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListEventUsersParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the scheduled event.")]
    pub event_id: String,
    #[schemars(description = "Max users to return (1-100, default 100).")]
    pub limit: Option<u32>,
    #[schemars(description = "Include guild member object for each user.")]
    pub with_member: Option<bool>,
    #[schemars(description = "Get users before this user ID.")]
    pub before: Option<String>,
    #[schemars(description = "Get users after this user ID.")]
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageStageInstanceParams {
    #[schemars(description = "Action: 'get', 'create', 'modify', or 'delete'. Requires Stage Moderator permissions (MANAGE_CHANNELS + MUTE_MEMBERS + MOVE_MEMBERS) for create/modify/delete.")]
    pub action: String,
    #[schemars(description = "Snowflake ID of the Stage channel.")]
    pub channel_id: String,
    #[schemars(description = "Stage topic (1-120 chars; required for 'create', optional for 'modify').")]
    pub topic: Option<String>,
    #[schemars(description = "Privacy level (2=GUILD_ONLY).")]
    pub privacy_level: Option<u8>,
    #[schemars(description = "For 'create': notify @everyone that the Stage started (requires MENTION_EVERYONE).")]
    pub send_start_notification: Option<bool>,
    #[schemars(description = "For 'create': optional guild_scheduled_event_id linked to this Stage.")]
    pub guild_scheduled_event_id: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageVoiceParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'list_regions', 'get_user_voice_state', or 'modify_user_voice_state' (Stage speaker suppress/invite).")]
    pub action: String,
    #[schemars(description = "User snowflake ID (or '@me' for the bot itself). Required for get/modify voice state.")]
    pub user_id: Option<String>,
    #[schemars(description = "For modify_user_voice_state: Stage channel_id the user is connected to.")]
    pub channel_id: Option<String>,
    #[schemars(description = "For modify_user_voice_state: suppress=true moves to audience, suppress=false invites/promotes to speaker (requires MUTE_MEMBERS for other users).")]
    pub suppress: Option<bool>,
    #[schemars(description = "For modify_user_voice_state with user_id='@me' in a Stage channel: ISO8601 timestamp to request to speak, or empty string to cancel request.")]
    pub request_to_speak_timestamp: Option<String>,
}

#[tool_router(router = events_voice_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List all scheduled events in a guild.")]
    async fn list_scheduled_events(
        &self,
        Parameters(params): Parameters<ListScheduledEventsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let query = vec![(
            "with_user_count".into(),
            params.with_user_count.unwrap_or(true).to_string(),
        )];
        let path = format!("/guilds/{}/scheduled-events", params.guild_id);
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Create a Guild Scheduled Event (Stage=1, Voice=2, or External=3). Requires CREATE_EVENTS or MANAGE_EVENTS.")]
    async fn create_scheduled_event(
        &self,
        Parameters(params): Parameters<CreateScheduledEventParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if !(1..=3).contains(&params.entity_type) {
            return err_result(DiscordError::Validation(
                "entity_type must be 1 (STAGE_INSTANCE), 2 (VOICE), or 3 (EXTERNAL).".into(),
            ));
        }
        if let Some(ref cid) = params.channel_id {
            if let Err(e) = DiscordClient::validate_snowflake(cid, "channel_id") {
                return err_result(e);
            }
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        body.insert("entity_type".into(), json!(params.entity_type));
        body.insert(
            "privacy_level".into(),
            json!(params.privacy_level.unwrap_or(2)),
        );
        body.insert(
            "scheduled_start_time".into(),
            Value::String(params.scheduled_start_time),
        );
        insert_opt(&mut body, "scheduled_end_time", params.scheduled_end_time);
        insert_opt(&mut body, "description", params.description);
        insert_opt(&mut body, "channel_id", params.channel_id);
        if let Some(loc) = params.location {
            body.insert("entity_metadata".into(), json!({ "location": loc }));
        }
        insert_opt(&mut body, "image", params.image);

        let path = format!("/guilds/{}/scheduled-events", params.guild_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Modify a Guild Scheduled Event (including starting, completing, or canceling via status). Requires MANAGE_EVENTS.")]
    async fn modify_scheduled_event(
        &self,
        Parameters(params): Parameters<ModifyScheduledEventParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.event_id, "event_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        insert_opt(&mut body, "description", params.description);
        insert_opt(&mut body, "entity_type", params.entity_type);
        insert_opt(&mut body, "scheduled_start_time", params.scheduled_start_time);
        insert_opt(&mut body, "scheduled_end_time", params.scheduled_end_time);
        if let Some(cid) = params.channel_id {
            body.insert(
                "channel_id".into(),
                if cid.is_empty() { Value::Null } else { Value::String(cid) },
            );
        }
        if let Some(loc) = params.location {
            body.insert("entity_metadata".into(), json!({ "location": loc }));
        }
        insert_opt(&mut body, "status", params.status);
        insert_opt(&mut body, "image", params.image);

        let path = format!(
            "/guilds/{}/scheduled-events/{}",
            params.guild_id, params.event_id
        );
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Delete a Guild Scheduled Event. Requires MANAGE_EVENTS.")]
    async fn delete_scheduled_event(
        &self,
        Parameters(params): Parameters<ScheduledEventRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.event_id, "event_id") {
            return err_result(e);
        }
        let path = format!(
            "/guilds/{}/scheduled-events/{}",
            params.guild_id, params.event_id
        );
        to_tool_result(self.client.delete(&path, None).await)
    }

    #[tool(description = "List users subscribed/interested in a Guild Scheduled Event.")]
    async fn list_scheduled_event_users(
        &self,
        Parameters(params): Parameters<ListEventUsersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.event_id, "event_id") {
            return err_result(e);
        }
        let mut query = Vec::new();
        if let Some(limit) = params.limit {
            query.push(("limit".into(), limit.clamp(1, 100).to_string()));
        }
        if let Some(wm) = params.with_member {
            query.push(("with_member".into(), wm.to_string()));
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
        let path = format!(
            "/guilds/{}/scheduled-events/{}/users",
            params.guild_id, params.event_id
        );
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Get, create (open live stage), modify, or delete (close) a Stage Instance on a Stage channel.")]
    async fn manage_stage_instance(
        &self,
        Parameters(params): Parameters<ManageStageInstanceParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.channel_id, "channel_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "get" => {
                let path = format!("/stage-instances/{}", params.channel_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "create" => {
                let topic = match params.topic {
                    Some(t) if !t.trim().is_empty() => t,
                    _ => {
                        return err_result(DiscordError::Validation(
                            "topic (1-120 chars) is required when action='create'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("channel_id".into(), Value::String(params.channel_id));
                body.insert("topic".into(), Value::String(topic));
                body.insert(
                    "privacy_level".into(),
                    json!(params.privacy_level.unwrap_or(2)),
                );
                insert_opt(
                    &mut body,
                    "send_start_notification",
                    params.send_start_notification,
                );
                insert_opt(
                    &mut body,
                    "guild_scheduled_event_id",
                    params.guild_scheduled_event_id,
                );
                to_tool_result(
                    self.client
                        .post(
                            "/stage-instances",
                            Some(&Value::Object(body)),
                            params.audit_log_reason.as_deref(),
                        )
                        .await,
                )
            }
            "modify" => {
                let mut body = Map::new();
                insert_opt(&mut body, "topic", params.topic);
                insert_opt(&mut body, "privacy_level", params.privacy_level);
                let path = format!("/stage-instances/{}", params.channel_id);
                to_tool_result(
                    self.client
                        .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                        .await,
                )
            }
            "delete" => {
                let path = format!("/stage-instances/{}", params.channel_id);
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

    #[tool(description = "Inspect voice regions or inspect/modify a user's voice state in a guild (e.g. suppress/unsuppress Stage speakers). Note: streaming real-time audio requires Gateway + Voice UDP, not REST.")]
    async fn manage_voice(
        &self,
        Parameters(params): Parameters<ManageVoiceParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "list_regions" => {
                let path = format!("/guilds/{}/regions", params.guild_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "get_user_voice_state" => {
                let uid = params.user_id.as_deref().unwrap_or("@me");
                if uid != "@me" {
                    if let Err(e) = DiscordClient::validate_snowflake(uid, "user_id") {
                        return err_result(e);
                    }
                }
                let path = format!("/guilds/{}/voice-states/{uid}", params.guild_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "modify_user_voice_state" => {
                let uid = params.user_id.as_deref().unwrap_or("@me");
                if uid != "@me" {
                    if let Err(e) = DiscordClient::validate_snowflake(uid, "user_id") {
                        return err_result(e);
                    }
                }
                let mut body = Map::new();
                insert_opt(&mut body, "channel_id", params.channel_id);
                insert_opt(&mut body, "suppress", params.suppress);
                if let Some(ts) = params.request_to_speak_timestamp {
                    body.insert(
                        "request_to_speak_timestamp".into(),
                        if ts.is_empty() { Value::Null } else { Value::String(ts) },
                    );
                }
                let path = format!("/guilds/{}/voice-states/{uid}", params.guild_id);
                to_tool_result(self.client.patch(&path, &Value::Object(body), None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'list_regions', 'get_user_voice_state', or 'modify_user_voice_state'."
            ))),
        }
    }
}
