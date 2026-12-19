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
use crate::gateway::{
    GatewayConnectionState, default_non_privileged_intents, infer_intents_for_events,
    parse_intents,
};
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, ok_json, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConnectGatewayParams {
    #[schemars(description = "Optional list of Gateway intent names (e.g. ['GUILDS', 'GUILD_MESSAGES', 'GUILD_MESSAGE_REACTIONS', 'MESSAGE_CONTENT', 'GUILD_MEMBERS']) or ['ALL_NON_PRIVILEGED'] or ['ALL']. Defaults to all non-privileged intents. Note: GUILD_MEMBERS, GUILD_PRESENCES, and MESSAGE_CONTENT must be enabled in the Discord Developer Portal or Discord closes with 4014.")]
    pub intents: Option<Vec<String>>,
    #[schemars(description = "Optional initial presence object ({status?: 'online'|'idle'|'dnd'|'invisible', activities?: [{name, type}], afk?: bool}).")]
    pub presence: Option<Value>,
    #[schemars(description = "Seconds to wait for Discord READY handshake before returning (1-30, default 10).")]
    pub wait_ready_secs: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReconnectGatewayParams {
    #[schemars(description = "If false (default), closes non-1000 and Resumes (Op 6) on resume_gateway_url preserving sequence/session like Discord Op 7 Reconnect. If true, clears session and starts a fresh Identify (Op 2).")]
    pub fresh_session: Option<bool>,
    #[schemars(description = "Seconds to wait for RESUMED/READY confirmation (1-20, default 10).")]
    pub wait_secs: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubscribeGatewayEventsParams {
    #[schemars(description = "Optional custom subscription name/ID (e.g. 'mod-watch'). Auto-generated if omitted. Reusing an existing ID updates its filter.")]
    pub subscription_id: Option<String>,
    #[schemars(description = "Optional list of Discord Gateway dispatch event names to capture (e.g. ['MESSAGE_CREATE', 'MESSAGE_REACTION_ADD', 'GUILD_MEMBER_ADD', 'AUTO_MODERATION_ACTION_EXECUTION', 'GATEWAY_RECONNECT']). Omit or leave empty to subscribe to ALL events.")]
    pub event_types: Option<Vec<String>>,
    #[schemars(description = "Optional guild_id snowflake to only capture events for a specific server.")]
    pub guild_id: Option<String>,
    #[schemars(description = "Optional channel_id snowflake to only capture events for a specific channel or thread.")]
    pub channel_id: Option<String>,
    #[schemars(description = "Maximum events retained in this subscription's ring buffer (1-2000, default 250).")]
    pub max_buffer_size: Option<usize>,
    #[schemars(description = "If true (default) and the Gateway is currently disconnected, automatically connects using intents inferred from event_types (or explicit connect_intents).")]
    pub auto_connect: Option<bool>,
    #[schemars(description = "Optional explicit intent names to use if auto_connect starts the Gateway.")]
    pub connect_intents: Option<Vec<String>>,
    #[schemars(description = "When auto_connect infers intents for MESSAGE_CREATE/MESSAGE_UPDATE, include privileged MESSAGE_CONTENT intent (default false so bots without it don't get 4014).")]
    pub include_message_content_intent: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UnsubscribeGatewayEventsParams {
    #[schemars(description = "The subscription_id to remove, or '*' to remove all active subscriptions.")]
    pub subscription_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PollGatewayEventsParams {
    #[schemars(description = "Optional subscription_id to read from. If omitted, reads from the global Gateway event buffer.")]
    pub subscription_id: Option<String>,
    #[schemars(description = "Only return events with event_id strictly greater than this cursor.")]
    pub after_event_id: Option<u64>,
    #[schemars(description = "Maximum number of events to return (1-200, default 50).")]
    pub limit: Option<usize>,
    #[schemars(description = "Whether to remove returned events from the buffer (default true for subscriptions, false for global buffer).")]
    pub consume: Option<bool>,
    #[schemars(description = "Optional long-poll wait timeout in seconds (0-30, default 0). When > 0 and no events are buffered, waits in real time until at least one matching event arrives or the timeout expires.")]
    pub wait_timeout_secs: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateBotPresenceParams {
    #[schemars(description = "Bot online status: 'online', 'dnd', 'idle', or 'invisible'.")]
    pub status: String,
    #[schemars(description = "Optional activity display text (e.g. 'Helping manage the server').")]
    pub activity_name: Option<String>,
    #[schemars(description = "Activity type: 0=Playing, 1=Streaming, 2=Listening, 3=Watching, 4=Custom, 5=Competing (default 0).")]
    pub activity_type: Option<u8>,
    #[schemars(description = "Optional stream URL (Twitch/YouTube) when activity_type=1 (Streaming).")]
    pub activity_url: Option<String>,
    #[schemars(description = "Whether the bot is AFK (default false).")]
    pub afk: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RequestGuildMembersParams {
    #[schemars(description = "Snowflake ID of the guild. Results arrive asynchronously as GUILD_MEMBERS_CHUNK Gateway events (subscribe to GUILD_MEMBERS_CHUNK first).")]
    pub guild_id: String,
    #[schemars(description = "Prefix query matching usernames/nicknames (use '' with limit=0 to request all members; requires GUILD_MEMBERS privileged intent). Mutually exclusive with user_ids.")]
    pub query: Option<String>,
    #[schemars(description = "Maximum number of members to return (0 = all when query='', otherwise 1-100).")]
    pub limit: Option<u32>,
    #[schemars(description = "Specific list of up to 100 user snowflake IDs to fetch. Mutually exclusive with query.")]
    pub user_ids: Option<Vec<String>>,
    #[schemars(description = "Include member presence data (requires GUILD_PRESENCES privileged intent).")]
    pub presences: Option<bool>,
    #[schemars(description = "Optional nonce string (up to 32 chars) echoed back in GUILD_MEMBERS_CHUNK responses.")]
    pub nonce: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateVoiceStateParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Voice or Stage channel snowflake ID to join/move to, OR omit/pass empty string to disconnect from voice.")]
    pub channel_id: Option<String>,
    #[schemars(description = "Whether the bot is self-muted (default false).")]
    pub self_mute: Option<bool>,
    #[schemars(description = "Whether the bot is self-deafened (default false).")]
    pub self_deaf: Option<bool>,
}

#[tool_router(router = gateway_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Connect to the Discord Gateway v10 WebSocket with the specified intents, automatic heartbeating, Op 7 Reconnect + Op 6 Resume support, and Op 9 Invalid Session handling. Waits for READY and returns session metadata.")]
    async fn connect_gateway(
        &self,
        Parameters(params): Parameters<ConnectGatewayParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let intents = match params.intents {
            Some(ref list) if !list.is_empty() => match parse_intents(list) {
                Ok(mask) => mask,
                Err(e) => return err_result(e),
            },
            _ => default_non_privileged_intents(),
        };

        let wait_secs = params.wait_ready_secs.unwrap_or(10);
        match self
            .gateway
            .connect(intents, params.presence, None, wait_secs)
            .await
        {
            Ok(snap) => ok_json(&json!({
                "ok": true,
                "gateway": snap
            })),
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "Gracefully disconnect the active Discord Gateway WebSocket session.")]
    async fn disconnect_gateway(&self) -> Result<CallToolResult, ErrorData> {
        self.gateway.disconnect().await;
        let snap = self.gateway.status().await;
        ok_json(&json!({
            "ok": true,
            "gateway": snap
        }))
    }

    #[tool(description = "Trigger a graceful Discord Gateway Reconnect + Resume (Op 6 on resume_gateway_url, mirroring Discord Op 7 Reconnect), or a fresh Identify session when fresh_session=true.")]
    async fn reconnect_gateway(
        &self,
        Parameters(params): Parameters<ReconnectGatewayParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let fresh = params.fresh_session.unwrap_or(false);
        let wait_secs = params.wait_secs.unwrap_or(10);
        match self.gateway.force_reconnect(fresh, wait_secs).await {
            Ok(snap) => ok_json(&json!({
                "ok": true,
                "fresh_session": fresh,
                "gateway": snap
            })),
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "Inspect the Discord Gateway WebSocket status (connection state, session_id, resume_gateway_url, sequence number, heartbeat latency, reconnect/resume counters, active intents, and active subscriptions).")]
    async fn get_gateway_status(&self) -> Result<CallToolResult, ErrorData> {
        let snap = self.gateway.status().await;
        let subs = self.gateway.list_subscriptions().await;
        ok_json(&json!({
            "gateway": snap,
            "subscriptions": subs
        }))
    }

    #[tool(description = "Subscribe to real-time Discord Gateway events with optional filters (event_types, guild_id, channel_id). Auto-connects the Gateway if disconnected, then call poll_gateway_events (with optional long-poll wait_timeout_secs) to receive events.")]
    async fn subscribe_gateway_events(
        &self,
        Parameters(params): Parameters<SubscribeGatewayEventsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Some(ref gid) = params.guild_id {
            if let Err(e) = DiscordClient::validate_snowflake(gid, "guild_id") {
                return err_result(e);
            }
        }
        if let Some(ref cid) = params.channel_id {
            if let Err(e) = DiscordClient::validate_snowflake(cid, "channel_id") {
                return err_result(e);
            }
        }

        let summary = self
            .gateway
            .subscribe(
                params.subscription_id,
                params.event_types.clone(),
                params.guild_id,
                params.channel_id,
                params.max_buffer_size,
            )
            .await;

        let auto_connect = params.auto_connect.unwrap_or(true);
        let mut status = self.gateway.status().await;
        let mut auto_connected = false;

        if auto_connect
            && matches!(
                status.state,
                GatewayConnectionState::Disconnected | GatewayConnectionState::Failed
            )
        {
            let intents = match params.connect_intents {
                Some(ref list) if !list.is_empty() => match parse_intents(list) {
                    Ok(mask) => mask,
                    Err(e) => return err_result(e),
                },
                _ => {
                    let evs = params.event_types.unwrap_or_default();
                    let include_mc = params.include_message_content_intent.unwrap_or(false);
                    infer_intents_for_events(&evs, include_mc)
                }
            };
            match self.gateway.connect(intents, None, None, 10).await {
                Ok(snap) => {
                    status = snap;
                    auto_connected = true;
                }
                Err(e) => return err_result(e),
            }
        }

        ok_json(&json!({
            "ok": true,
            "subscription": summary,
            "auto_connected": auto_connected,
            "gateway_state": status.state,
            "gateway_intents": status.intents
        }))
    }

    #[tool(description = "Remove an active Gateway event subscription by subscription_id (or '*' to remove all subscriptions).")]
    async fn unsubscribe_gateway_events(
        &self,
        Parameters(params): Parameters<UnsubscribeGatewayEventsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        match self.gateway.unsubscribe(&params.subscription_id).await {
            Ok(removed) => ok_json(&json!({
                "ok": true,
                "removed_count": removed
            })),
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "List all active Gateway event subscriptions, their filters, buffered event counts, and dropped counts.")]
    async fn list_gateway_subscriptions(&self) -> Result<CallToolResult, ErrorData> {
        let subs = self.gateway.list_subscriptions().await;
        ok_json(&json!({
            "count": subs.len(),
            "subscriptions": subs
        }))
    }

    #[tool(description = "Read or long-poll (wait_timeout_secs up to 30s) real-time Discord Gateway events from a subscription_id (or global buffer).")]
    async fn poll_gateway_events(
        &self,
        Parameters(params): Parameters<PollGatewayEventsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let limit = params.limit.unwrap_or(50);
        let consume = params.consume.unwrap_or(params.subscription_id.is_some());
        let wait_secs = params.wait_timeout_secs.unwrap_or(0);

        match self
            .gateway
            .poll_events(
                params.subscription_id.as_deref(),
                params.after_event_id,
                limit,
                consume,
                wait_secs,
            )
            .await
        {
            Ok((events, remaining_buffered, dropped_count)) => {
                let last_event_id = events.last().map(|e| e.event_id);
                let gw = self.gateway.status().await;
                ok_json(&json!({
                    "gateway_state": gw.state,
                    "count": events.len(),
                    "last_event_id": last_event_id,
                    "remaining_buffered": remaining_buffered,
                    "dropped_count": dropped_count,
                    "events": events
                }))
            }
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "Update the bot's live Discord status and activity via Gateway Op 3 (Presence Update). Requires an active Gateway connection.")]
    async fn update_bot_presence(
        &self,
        Parameters(params): Parameters<UpdateBotPresenceParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let status = params.status.trim().to_ascii_lowercase();
        if !matches!(status.as_str(), "online" | "dnd" | "idle" | "invisible") {
            return err_result(DiscordError::Validation(format!(
                "Invalid status '{status}'. Expected 'online', 'dnd', 'idle', or 'invisible'."
            )));
        }

        let activities = if let Some(name) = params.activity_name {
            let act_type = params.activity_type.unwrap_or(0);
            let mut act = Map::new();
            act.insert("name".into(), Value::String(name.clone()));
            act.insert("type".into(), json!(act_type));
            if act_type == 4 {
                // Custom status uses `state` for displayed text
                act.insert("state".into(), Value::String(name));
            }
            if let Some(url) = params.activity_url {
                act.insert("url".into(), Value::String(url));
            }
            vec![Value::Object(act)]
        } else {
            vec![]
        };

        let presence = json!({
            "since": Value::Null,
            "activities": activities,
            "status": status,
            "afk": params.afk.unwrap_or(false)
        });

        match self.gateway.send_presence_update(presence.clone()).await {
            Ok(()) => ok_json(&json!({
                "ok": true,
                "presence": presence
            })),
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "Send Gateway Op 8 (Request Guild Members) to request offline/filtered guild members. Results arrive as GUILD_MEMBERS_CHUNK events on your subscription.")]
    async fn request_guild_members(
        &self,
        Parameters(params): Parameters<RequestGuildMembersParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        body.insert("guild_id".into(), Value::String(params.guild_id));

        if let Some(user_ids) = params.user_ids {
            if user_ids.is_empty() || user_ids.len() > 100 {
                return err_result(DiscordError::Validation(
                    "user_ids must contain between 1 and 100 user snowflakes.".into(),
                ));
            }
            for uid in &user_ids {
                if let Err(e) = DiscordClient::validate_snowflake(uid, "user_ids[]") {
                    return err_result(e);
                }
            }
            body.insert("user_ids".into(), json!(user_ids));
        } else {
            body.insert(
                "query".into(),
                Value::String(params.query.unwrap_or_default()),
            );
            body.insert("limit".into(), json!(params.limit.unwrap_or(0)));
        }

        if let Some(presences) = params.presences {
            body.insert("presences".into(), json!(presences));
        }
        if let Some(nonce) = params.nonce {
            body.insert("nonce".into(), Value::String(nonce));
        }

        match self
            .gateway
            .send_request_guild_members(Value::Object(body.clone()))
            .await
        {
            Ok(()) => ok_json(&json!({
                "ok": true,
                "sent": Value::Object(body),
                "note": "Member chunks arrive asynchronously as GUILD_MEMBERS_CHUNK Gateway events. Poll your subscription via poll_gateway_events."
            })),
            Err(e) => err_result(e),
        }
    }

    #[tool(description = "Fetch Discord Gateway Bot metadata (GET /gateway/bot): WebSocket URL, recommended shard count, and remaining session_start_limit quota (total, remaining, reset_after, max_concurrency).")]
    async fn get_gateway_bot_info(&self) -> Result<CallToolResult, ErrorData> {
        to_tool_result(self.client.get("/gateway/bot", None).await)
    }

    #[tool(description = "Send Gateway Op 4 (Update Voice State) to join, move between, or leave a voice/stage channel (signaling only; does not stream audio). Requires an active Gateway connection.")]
    async fn update_voice_state(
        &self,
        Parameters(params): Parameters<UpdateVoiceStateParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let channel_val = match params.channel_id {
            Some(ref cid) if !cid.trim().is_empty() => {
                if let Err(e) = DiscordClient::validate_snowflake(cid, "channel_id") {
                    return err_result(e);
                }
                Value::String(cid.trim().to_string())
            }
            _ => Value::Null,
        };
        let payload = json!({
            "guild_id": params.guild_id,
            "channel_id": channel_val,
            "self_mute": params.self_mute.unwrap_or(false),
            "self_deaf": params.self_deaf.unwrap_or(false)
        });
        match self.gateway.send_voice_state_update(payload.clone()).await {
            Ok(()) => ok_json(&json!({
                "ok": true,
                "sent": payload,
                "note": "Voice state changes trigger VOICE_STATE_UPDATE and VOICE_SERVER_UPDATE Gateway events. Note: Op 4 handles voice channel signaling only (not real-time audio streaming)."
            })),
            Err(e) => err_result(e),
        }
    }
}
