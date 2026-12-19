use chrono::{DateTime, Utc};
use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::DiscordError;
use crate::gateway::ALL_INTENTS;
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, ok_json};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MessageFormattingGuideParams {
    #[schemars(description = "Optional Unix epoch timestamp in seconds to generate ready-to-paste <t:TIMESTAMP:STYLE> strings for all 9 Discord timestamp styles.")]
    pub unix_timestamp: Option<i64>,
    #[schemars(description = "Optional RFC3339/ISO8601 timestamp (e.g. '2026-12-25T15:00:00Z') to convert into all 9 Discord <t:...:STYLE> tags.")]
    pub iso_timestamp: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AttachmentCdnGuideParams {
    #[schemars(description = "Optional signed Discord CDN attachment URL to inspect (parses hex ex/is timestamps, expiration status, remaining seconds, and returns the clean query-less base URL).")]
    pub inspect_cdn_url: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ComponentsGuideParams {
    #[schemars(description = "Optional section filter: 'all' (default), 'v1', 'v2', 'types', or 'examples'.")]
    pub section: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GatewayEventsGuideParams {
    #[schemars(description = "Optional category filter: 'all' (default), 'lifecycle', 'send_events', 'guilds', 'channels_threads', 'messages_reactions_polls', 'members_moderation', 'automod', 'voice_stage_expressions', 'events_invites_webhooks', 'interactions_apps_monetization', or 'mcp_synthetic'.")]
    pub category: Option<String>,
    #[schemars(description = "Optional Gateway intent name filter (e.g. 'GUILDS', 'GUILD_MESSAGES', 'GUILD_MEMBERS', 'MESSAGE_CONTENT', or 'NONE' for always-received unassigned events).")]
    pub intent: Option<String>,
    #[schemars(description = "Optional case-insensitive event name or substring search (e.g. 'MESSAGE_CREATE', 'POLL', 'RECONNECT', 'VOICE').")]
    pub event_name: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct GatewayEventDoc {
    pub name: &'static str,
    pub direction: &'static str,
    pub opcode: u8,
    pub category: &'static str,
    pub intents: &'static [&'static str],
    pub privileged_note: Option<&'static str>,
    pub description: &'static str,
}

/// Complete Discord Gateway v10 Receive Events, Send Events, and `discord-mcp` synthetic lifecycle events.
pub const ALL_GATEWAY_EVENTS: &[GatewayEventDoc] = &[
    // --- Protocol & Lifecycle Receive Events ---
    GatewayEventDoc { name: "HELLO", direction: "receive", opcode: 10, category: "lifecycle", intents: &[], privileged_note: None, description: "Sent immediately on WebSocket connect; provides `heartbeat_interval` (ms)." },
    GatewayEventDoc { name: "HEARTBEAT", direction: "receive", opcode: 1, category: "lifecycle", intents: &[], privileged_note: None, description: "Server requests an immediate Heartbeat (Op 1) response with the latest sequence number." },
    GatewayEventDoc { name: "HEARTBEAT_ACK", direction: "receive", opcode: 11, category: "lifecycle", intents: &[], privileged_note: None, description: "Acknowledges a client Heartbeat; missing an ACK before the next tick indicates a zombie connection." },
    GatewayEventDoc { name: "RECONNECT", direction: "receive", opcode: 7, category: "lifecycle", intents: &[], privileged_note: None, description: "Discord requests the client close non-1000 and immediately reconnect + Resume (Op 6) on `resume_gateway_url`." },
    GatewayEventDoc { name: "INVALID_SESSION", direction: "receive", opcode: 9, category: "lifecycle", intents: &[], privileged_note: None, description: "Session invalidated; `d: true` means resumable via Op 6, `d: false` requires waiting 1–5s and fresh Op 2 Identify." },
    GatewayEventDoc { name: "READY", direction: "receive", opcode: 0, category: "lifecycle", intents: &[], privileged_note: None, description: "Initial handshake complete; returns `session_id`, `resume_gateway_url`, `user`, `application`, and unavailable `guilds`." },
    GatewayEventDoc { name: "RESUMED", direction: "receive", opcode: 0, category: "lifecycle", intents: &[], privileged_note: None, description: "Sent after replaying missed events following a successful Op 6 Resume." },
    GatewayEventDoc { name: "USER_UPDATE", direction: "receive", opcode: 0, category: "lifecycle", intents: &[], privileged_note: None, description: "Properties about the current bot user changed." },

    // --- Send Events (Client -> Discord) ---
    GatewayEventDoc { name: "HEARTBEAT_SEND", direction: "send", opcode: 1, category: "send_events", intents: &[], privileged_note: None, description: "Maintains an active Gateway connection; sent periodically with last sequence `s` (handled automatically by discord-mcp)." },
    GatewayEventDoc { name: "IDENTIFY", direction: "send", opcode: 2, category: "send_events", intents: &[], privileged_note: None, description: "Triggers initial handshake with bot token, intents bitfield, properties, and optional presence (`connect_gateway`)." },
    GatewayEventDoc { name: "UPDATE_PRESENCE", direction: "send", opcode: 3, category: "send_events", intents: &[], privileged_note: None, description: "Updates the bot's live status and activity (`update_bot_presence`)." },
    GatewayEventDoc { name: "UPDATE_VOICE_STATE", direction: "send", opcode: 4, category: "send_events", intents: &[], privileged_note: None, description: "Joins, moves between, or leaves a voice/stage channel (`update_voice_state`)." },
    GatewayEventDoc { name: "RESUME", direction: "send", opcode: 6, category: "send_events", intents: &[], privileged_note: None, description: "Replays missed events on `resume_gateway_url` using `session_id` and `seq` (handled automatically & via `reconnect_gateway`)." },
    GatewayEventDoc { name: "REQUEST_GUILD_MEMBERS", direction: "send", opcode: 8, category: "send_events", intents: &[], privileged_note: Some("Requires GUILD_MEMBERS intent for empty query / bulk listing; GUILD_PRESENCES for `presences: true`."), description: "Requests offline/filtered guild members; replies arrive as `GUILD_MEMBERS_CHUNK` (`request_guild_members`)." },
    GatewayEventDoc { name: "REQUEST_SOUNDBOARD_SOUNDS", direction: "send", opcode: 31, category: "send_events", intents: &[], privileged_note: None, description: "Requests soundboard sounds for a list of guild IDs; replies arrive as `SOUNDBOARD_SOUNDS`." },

    // --- Guilds & Roles ---
    GatewayEventDoc { name: "GUILD_CREATE", direction: "receive", opcode: 0, category: "guilds", intents: &["GUILDS"], privileged_note: None, description: "Lazy-load of an existing guild on READY, guild became available after outage, or bot joined a new guild." },
    GatewayEventDoc { name: "GUILD_UPDATE", direction: "receive", opcode: 0, category: "guilds", intents: &["GUILDS"], privileged_note: None, description: "Guild settings or metadata were updated." },
    GatewayEventDoc { name: "GUILD_DELETE", direction: "receive", opcode: 0, category: "guilds", intents: &["GUILDS"], privileged_note: None, description: "Guild became unavailable (`unavailable: true`) or bot was removed/kicked from the guild." },
    GatewayEventDoc { name: "GUILD_ROLE_CREATE", direction: "receive", opcode: 0, category: "guilds", intents: &["GUILDS"], privileged_note: None, description: "A guild role was created." },
    GatewayEventDoc { name: "GUILD_ROLE_UPDATE", direction: "receive", opcode: 0, category: "guilds", intents: &["GUILDS"], privileged_note: None, description: "A guild role was updated." },
    GatewayEventDoc { name: "GUILD_ROLE_DELETE", direction: "receive", opcode: 0, category: "guilds", intents: &["GUILDS"], privileged_note: None, description: "A guild role was deleted." },

    // --- Channels & Threads ---
    GatewayEventDoc { name: "CHANNEL_CREATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "A new guild channel relevant to the bot was created." },
    GatewayEventDoc { name: "CHANNEL_UPDATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "A channel's settings or permission overwrites were updated." },
    GatewayEventDoc { name: "CHANNEL_DELETE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "A channel relevant to the bot was deleted." },
    GatewayEventDoc { name: "CHANNEL_PINS_UPDATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS", "DIRECT_MESSAGES"], privileged_note: None, description: "A message was pinned or unpinned in a channel (not sent when a pinned message is deleted)." },
    GatewayEventDoc { name: "THREAD_CREATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "A thread was created (or the bot was added to an existing private thread)." },
    GatewayEventDoc { name: "THREAD_UPDATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "A thread was updated (e.g. name, archived, locked)." },
    GatewayEventDoc { name: "THREAD_DELETE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "A thread relevant to the bot was deleted." },
    GatewayEventDoc { name: "THREAD_LIST_SYNC", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "Sent when gaining access to a channel; lists all active threads the bot can view." },
    GatewayEventDoc { name: "THREAD_MEMBER_UPDATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS"], privileged_note: None, description: "The thread member object for the current bot user was updated." },
    GatewayEventDoc { name: "THREAD_MEMBERS_UPDATE", direction: "receive", opcode: 0, category: "channels_threads", intents: &["GUILDS", "GUILD_MEMBERS"], privileged_note: Some("Without GUILD_MEMBERS privileged intent, only fires for the bot itself."), description: "Anyone was added to or removed from a thread." },

    // --- Messages, Reactions, Typing & Polls ---
    GatewayEventDoc { name: "MESSAGE_CREATE", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGES", "DIRECT_MESSAGES"], privileged_note: Some("Requires MESSAGE_CONTENT privileged intent to read other users' `content`, `embeds`, `attachments`, `components`, and `poll` in guilds (unless bot is mentioned or in DMs)."), description: "A message was created in a guild channel or DM." },
    GatewayEventDoc { name: "MESSAGE_UPDATE", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGES", "DIRECT_MESSAGES"], privileged_note: Some("Requires MESSAGE_CONTENT privileged intent for full body fields in guilds."), description: "A message was edited or its embeds/flags were updated." },
    GatewayEventDoc { name: "MESSAGE_DELETE", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGES", "DIRECT_MESSAGES"], privileged_note: None, description: "A message was deleted (provides `id`, `channel_id`, and optional `guild_id`)." },
    GatewayEventDoc { name: "MESSAGE_DELETE_BULK", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGES"], privileged_note: None, description: "Multiple messages were deleted at once via bulk-delete." },
    GatewayEventDoc { name: "MESSAGE_REACTION_ADD", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_REACTIONS", "DIRECT_MESSAGE_REACTIONS"], privileged_note: None, description: "A user added a reaction (normal or burst/super reaction) to a message." },
    GatewayEventDoc { name: "MESSAGE_REACTION_REMOVE", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_REACTIONS", "DIRECT_MESSAGE_REACTIONS"], privileged_note: None, description: "A user removed a reaction from a message." },
    GatewayEventDoc { name: "MESSAGE_REACTION_REMOVE_ALL", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_REACTIONS", "DIRECT_MESSAGE_REACTIONS"], privileged_note: None, description: "All reactions were explicitly cleared from a message." },
    GatewayEventDoc { name: "MESSAGE_REACTION_REMOVE_EMOJI", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_REACTIONS", "DIRECT_MESSAGE_REACTIONS"], privileged_note: None, description: "All instances of a single emoji were cleared from a message." },
    GatewayEventDoc { name: "TYPING_START", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_TYPING", "DIRECT_MESSAGE_TYPING"], privileged_note: None, description: "A user started typing in a channel." },
    GatewayEventDoc { name: "MESSAGE_POLL_VOTE_ADD", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_POLLS", "DIRECT_MESSAGE_POLLS"], privileged_note: None, description: "A user voted on a native Discord Poll." },
    GatewayEventDoc { name: "MESSAGE_POLL_VOTE_REMOVE", direction: "receive", opcode: 0, category: "messages_reactions_polls", intents: &["GUILD_MESSAGE_POLLS", "DIRECT_MESSAGE_POLLS"], privileged_note: None, description: "A user removed their vote from a native Discord Poll." },

    // --- Members, Presences & Moderation ---
    GatewayEventDoc { name: "GUILD_MEMBER_ADD", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MEMBERS"], privileged_note: Some("Requires GUILD_MEMBERS privileged intent."), description: "A new user joined a guild." },
    GatewayEventDoc { name: "GUILD_MEMBER_UPDATE", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MEMBERS"], privileged_note: Some("Requires GUILD_MEMBERS privileged intent."), description: "A guild member's roles, nickname, avatar, boost status, or timeout changed." },
    GatewayEventDoc { name: "GUILD_MEMBER_REMOVE", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MEMBERS"], privileged_note: Some("Requires GUILD_MEMBERS privileged intent."), description: "A user left, was kicked, or was banned from a guild." },
    GatewayEventDoc { name: "GUILD_MEMBERS_CHUNK", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MEMBERS"], privileged_note: Some("Response to Op 8 Request Guild Members."), description: "Chunk of guild member objects returned in response to `request_guild_members`." },
    GatewayEventDoc { name: "PRESENCE_UPDATE", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_PRESENCES"], privileged_note: Some("Requires GUILD_PRESENCES privileged intent."), description: "A guild member's online status (online/idle/dnd/offline) or current activity changed." },
    GatewayEventDoc { name: "GUILD_AUDIT_LOG_ENTRY_CREATE", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MODERATION"], privileged_note: Some("Bot also requires VIEW_AUDIT_LOG permission in the guild."), description: "A new Audit Log entry was created in a guild." },
    GatewayEventDoc { name: "GUILD_BAN_ADD", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MODERATION"], privileged_note: None, description: "A user was banned from a guild." },
    GatewayEventDoc { name: "GUILD_BAN_REMOVE", direction: "receive", opcode: 0, category: "members_moderation", intents: &["GUILD_MODERATION"], privileged_note: None, description: "A user was unbanned from a guild." },

    // --- Auto Moderation ---
    GatewayEventDoc { name: "AUTO_MODERATION_RULE_CREATE", direction: "receive", opcode: 0, category: "automod", intents: &["AUTO_MODERATION_CONFIGURATION"], privileged_note: Some("Bot also requires MANAGE_GUILD permission."), description: "An Auto Moderation rule was created." },
    GatewayEventDoc { name: "AUTO_MODERATION_RULE_UPDATE", direction: "receive", opcode: 0, category: "automod", intents: &["AUTO_MODERATION_CONFIGURATION"], privileged_note: Some("Bot also requires MANAGE_GUILD permission."), description: "An Auto Moderation rule was updated." },
    GatewayEventDoc { name: "AUTO_MODERATION_RULE_DELETE", direction: "receive", opcode: 0, category: "automod", intents: &["AUTO_MODERATION_CONFIGURATION"], privileged_note: Some("Bot also requires MANAGE_GUILD permission."), description: "An Auto Moderation rule was deleted." },
    GatewayEventDoc { name: "AUTO_MODERATION_ACTION_EXECUTION", direction: "receive", opcode: 0, category: "automod", intents: &["AUTO_MODERATION_EXECUTION"], privileged_note: Some("Bot also requires MANAGE_GUILD; `content` and `matched_content` require MESSAGE_CONTENT privileged intent."), description: "An Auto Moderation rule triggered and executed an action (block, alert, timeout, block interaction)." },

    // --- Voice, Stage & Expressions/Soundboard ---
    GatewayEventDoc { name: "VOICE_STATE_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_VOICE_STATES"], privileged_note: None, description: "Someone joined, left, moved voice channels, or changed mute/deafen/suppress/stream state." },
    GatewayEventDoc { name: "VOICE_SERVER_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &[], privileged_note: None, description: "Sent when a guild's voice server is allocated/updated following Op 4 Update Voice State (provides voice `token` and `endpoint`)." },
    GatewayEventDoc { name: "VOICE_CHANNEL_EFFECT_SEND", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_VOICE_STATES"], privileged_note: None, description: "A user sent an emoji animation or soundboard effect in a voice channel the bot is connected to." },
    GatewayEventDoc { name: "STAGE_INSTANCE_CREATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILDS"], privileged_note: None, description: "A live Stage Instance was created (opened)." },
    GatewayEventDoc { name: "STAGE_INSTANCE_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILDS"], privileged_note: None, description: "A live Stage Instance topic or privacy level was updated." },
    GatewayEventDoc { name: "STAGE_INSTANCE_DELETE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILDS"], privileged_note: None, description: "A live Stage Instance was deleted (closed)." },
    GatewayEventDoc { name: "GUILD_EMOJIS_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_EXPRESSIONS"], privileged_note: None, description: "A guild's custom emojis list was updated." },
    GatewayEventDoc { name: "GUILD_STICKERS_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_EXPRESSIONS"], privileged_note: None, description: "A guild's custom stickers list was updated." },
    GatewayEventDoc { name: "GUILD_SOUNDBOARD_SOUND_CREATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_EXPRESSIONS"], privileged_note: None, description: "A guild soundboard sound was created." },
    GatewayEventDoc { name: "GUILD_SOUNDBOARD_SOUND_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_EXPRESSIONS"], privileged_note: None, description: "A guild soundboard sound was updated." },
    GatewayEventDoc { name: "GUILD_SOUNDBOARD_SOUND_DELETE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_EXPRESSIONS"], privileged_note: None, description: "A guild soundboard sound was deleted." },
    GatewayEventDoc { name: "GUILD_SOUNDBOARD_SOUNDS_UPDATE", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &["GUILD_EXPRESSIONS"], privileged_note: None, description: "Multiple guild soundboard sounds were updated at once." },
    GatewayEventDoc { name: "SOUNDBOARD_SOUNDS", direction: "receive", opcode: 0, category: "voice_stage_expressions", intents: &[], privileged_note: None, description: "Response to Op 31 Request Soundboard Sounds containing a guild's soundboard sounds." },

    // --- Scheduled Events, Invites, Webhooks & Integrations ---
    GatewayEventDoc { name: "GUILD_SCHEDULED_EVENT_CREATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_SCHEDULED_EVENTS"], privileged_note: None, description: "A Guild Scheduled Event was created." },
    GatewayEventDoc { name: "GUILD_SCHEDULED_EVENT_UPDATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_SCHEDULED_EVENTS"], privileged_note: None, description: "A Guild Scheduled Event was updated (including status transitions)." },
    GatewayEventDoc { name: "GUILD_SCHEDULED_EVENT_DELETE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_SCHEDULED_EVENTS"], privileged_note: None, description: "A Guild Scheduled Event was deleted." },
    GatewayEventDoc { name: "GUILD_SCHEDULED_EVENT_USER_ADD", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_SCHEDULED_EVENTS"], privileged_note: None, description: "A user subscribed as interested in a Guild Scheduled Event." },
    GatewayEventDoc { name: "GUILD_SCHEDULED_EVENT_USER_REMOVE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_SCHEDULED_EVENTS"], privileged_note: None, description: "A user unsubscribed from a Guild Scheduled Event." },
    GatewayEventDoc { name: "INVITE_CREATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_INVITES"], privileged_note: None, description: "A new invite was created for a channel." },
    GatewayEventDoc { name: "INVITE_DELETE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_INVITES"], privileged_note: None, description: "An invite was deleted or expired." },
    GatewayEventDoc { name: "WEBHOOKS_UPDATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_WEBHOOKS"], privileged_note: None, description: "A guild channel's webhook was created, updated, or deleted." },
    GatewayEventDoc { name: "GUILD_INTEGRATIONS_UPDATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_INTEGRATIONS"], privileged_note: None, description: "A guild's integrations list was updated." },
    GatewayEventDoc { name: "INTEGRATION_CREATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_INTEGRATIONS"], privileged_note: None, description: "A guild integration was created." },
    GatewayEventDoc { name: "INTEGRATION_UPDATE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_INTEGRATIONS"], privileged_note: None, description: "A guild integration was updated." },
    GatewayEventDoc { name: "INTEGRATION_DELETE", direction: "receive", opcode: 0, category: "events_invites_webhooks", intents: &["GUILD_INTEGRATIONS"], privileged_note: None, description: "A guild integration was deleted." },

    // --- Interactions, App Commands & Monetization (Unassigned / Always Sent) ---
    GatewayEventDoc { name: "INTERACTION_CREATE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: Some("Must be acknowledged within 3 seconds via `respond_to_interaction`, or enable `configure_interaction_auto_defer`."), description: "A user invoked a slash command, context menu, button, select menu, autocomplete, or modal submit." },
    GatewayEventDoc { name: "APPLICATION_COMMAND_PERMISSIONS_UPDATE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "An application command's permission overrides were updated in a guild." },
    GatewayEventDoc { name: "ENTITLEMENT_CREATE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "A user or guild received an app monetization entitlement (purchase or test entitlement)." },
    GatewayEventDoc { name: "ENTITLEMENT_UPDATE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "An app monetization entitlement was updated (e.g. renewal or consumption)." },
    GatewayEventDoc { name: "ENTITLEMENT_DELETE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "An app monetization entitlement was deleted or refunded." },
    GatewayEventDoc { name: "SUBSCRIPTION_CREATE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "A recurring app monetization subscription was created." },
    GatewayEventDoc { name: "SUBSCRIPTION_UPDATE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "A recurring app monetization subscription changed status/billing state." },
    GatewayEventDoc { name: "SUBSCRIPTION_DELETE", direction: "receive", opcode: 0, category: "interactions_apps_monetization", intents: &[], privileged_note: None, description: "A recurring app monetization subscription ended." },

    // --- discord-mcp Synthetic Lifecycle Events (Subscribable via subscribe_gateway_events) ---
    GatewayEventDoc { name: "GATEWAY_RECONNECT", direction: "mcp_synthetic", opcode: 7, category: "mcp_synthetic", intents: &[], privileged_note: None, description: "Emitted by discord-mcp when Discord sends Op 7 Reconnect, a heartbeat ACK times out (zombie), or `reconnect_gateway` is invoked." },
    GatewayEventDoc { name: "GATEWAY_INVALID_SESSION", direction: "mcp_synthetic", opcode: 9, category: "mcp_synthetic", intents: &[], privileged_note: None, description: "Emitted by discord-mcp when Discord sends Op 9 Invalid Session (includes `resumable` boolean)." },
    GatewayEventDoc { name: "GATEWAY_DISCONNECTED", direction: "mcp_synthetic", opcode: 0, category: "mcp_synthetic", intents: &[], privileged_note: None, description: "Emitted by discord-mcp on WebSocket close frames with `code`, `name`, `will_reconnect`, and `will_resume`." },
];

/// Parses a signed Discord CDN attachment URL, decoding hex `ex` (expiration) and `is` (issued)
/// query parameters into RFC3339 timestamps and checking expiration.
pub fn inspect_signed_cdn_url(raw_url: &str) -> Result<Value, DiscordError> {
    let trimmed = raw_url.trim();
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|e| DiscordError::Validation(format!("Invalid URL '{trimmed}': {e}")))?;

    let mut clean = parsed.clone();
    clean.set_query(None);
    clean.set_fragment(None);

    let mut ex_hex: Option<String> = None;
    let mut is_hex: Option<String> = None;
    let mut hm_sig: Option<String> = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "ex" => ex_hex = Some(v.into_owned()),
            "is" => is_hex = Some(v.into_owned()),
            "hm" => hm_sig = Some(v.into_owned()),
            _ => {}
        }
    }

    let now_secs = Utc::now().timestamp();
    let ex_unix = ex_hex
        .as_deref()
        .and_then(|h| i64::from_str_radix(h, 16).ok());
    let is_unix = is_hex
        .as_deref()
        .and_then(|h| i64::from_str_radix(h, 16).ok());

    let ex_iso = ex_unix.and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0).map(|d| d.to_rfc3339()));
    let is_iso = is_unix.and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0).map(|d| d.to_rfc3339()));
    let seconds_remaining = ex_unix.map(|ts| ts - now_secs);
    let is_expired = seconds_remaining.map(|rem| rem <= 0);

    Ok(json!({
        "original_url": trimmed,
        "base_url_without_query": clean.as_str(),
        "is_signed": ex_hex.is_some() && is_hex.is_some() && hm_sig.is_some(),
        "parameters": {
            "ex_hex": ex_hex,
            "ex_unix": ex_unix,
            "ex_utc": ex_iso,
            "is_hex": is_hex,
            "is_unix": is_unix,
            "is_utc": is_iso,
            "hm_present": hm_sig.is_some()
        },
        "is_expired": is_expired,
        "seconds_remaining": seconds_remaining,
        "guidance": "Do not persist signed attachment URLs in databases. Store channel_id + message_id and re-fetch via get_message for a fresh signature, or pass base_url_without_query into Discord API fields (like embed image url) so Discord refreshes it automatically."
    }))
}

pub fn format_discord_timestamps(unix_secs: i64) -> Value {
    json!({
        "unix_seconds": unix_secs,
        "utc": DateTime::<Utc>::from_timestamp(unix_secs, 0).map(|d| d.to_rfc3339()),
        "tags": {
            "default": format!("<t:{unix_secs}>"),
            "t_short_time": format!("<t:{unix_secs}:t>"),
            "T_medium_time": format!("<t:{unix_secs}:T>"),
            "d_short_date": format!("<t:{unix_secs}:d>"),
            "D_long_date": format!("<t:{unix_secs}:D>"),
            "f_long_date_short_time": format!("<t:{unix_secs}:f>"),
            "F_full_date_short_time": format!("<t:{unix_secs}:F>"),
            "s_short_date_short_time": format!("<t:{unix_secs}:s>"),
            "S_short_date_medium_time": format!("<t:{unix_secs}:S>"),
            "R_relative_time": format!("<t:{unix_secs}:R>")
        }
    })
}

#[tool_router(router = guide_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Get the official Discord Message Formatting reference (mentions, channels, roles, slash commands, custom emojis, all 9 localized timestamp styles, guild navigation links, and Discord Markdown). Optionally pass unix_timestamp or iso_timestamp to generate ready-to-paste <t:...:STYLE> tags.")]
    async fn get_message_formatting_guide(
        &self,
        Parameters(params): Parameters<MessageFormattingGuideParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if params.unix_timestamp.is_some() || params.iso_timestamp.is_some() {
            let ts = if let Some(u) = params.unix_timestamp {
                u
            } else if let Some(iso) = params.iso_timestamp {
                let dt = DateTime::parse_from_rfc3339(iso.trim()).map_err(|e| {
                    DiscordError::Validation(format!(
                        "Invalid iso_timestamp '{iso}': expected RFC3339 like '2026-12-25T15:00:00Z' ({e})."
                    ))
                });
                match dt {
                    Ok(d) => d.timestamp(),
                    Err(e) => return err_result(e),
                }
            } else {
                unreachable!()
            };
            return ok_json(&format_discord_timestamps(ts));
        }

        ok_json(&json!({
            "reference_url": "https://docs.discord.com/developers/reference#message-formatting",
            "entity_formats": [
                { "type": "User", "syntax": "<@USER_ID>", "example": "<@80351110224678912>", "note": "<@!USER_ID> is deprecated" },
                { "type": "Channel or Thread", "syntax": "<#CHANNEL_ID>", "example": "<#103735883630395392>" },
                { "type": "Role", "syntax": "<@&ROLE_ID>", "example": "<@&165511591545143296>" },
                { "type": "Game Profile", "syntax": "<@$GAME_ID>", "example": "<@$356869127241072640>" },
                { "type": "Slash Command", "syntax": "</NAME:COMMAND_ID>", "example": "</ping:123456789012345678>" },
                { "type": "Slash Subcommand", "syntax": "</NAME SUBCOMMAND:COMMAND_ID>", "example": "</config set:123456789012345678>" },
                { "type": "Slash Subcommand Group", "syntax": "</NAME GROUP SUBCOMMAND:COMMAND_ID>", "example": "</role user add:123456789012345678>" },
                { "type": "Custom Emoji", "syntax": "<:NAME:EMOJI_ID>", "example": "<:party:216154654256398347>" },
                { "type": "Animated Custom Emoji", "syntax": "<a:NAME:EMOJI_ID>", "example": "<a:blob:392938283556143104>" },
                { "type": "Unix Timestamp", "syntax": "<t:UNIX_SECONDS> or <t:UNIX_SECONDS:STYLE>", "example": "<t:1797650000:R>" },
                { "type": "Guild Navigation", "syntax": "<id:TYPE>", "example": "<id:customize>" }
            ],
            "timestamp_styles": [
                { "style": "t", "description": "Short Time", "example_output": "16:20" },
                { "style": "T", "description": "Medium Time", "example_output": "16:20:30" },
                { "style": "d", "description": "Short Date", "example_output": "20/04/2021" },
                { "style": "D", "description": "Long Date", "example_output": "April 20, 2021" },
                { "style": "f", "description": "Long Date, Short Time (default if omitted)", "example_output": "April 20, 2021 at 16:20" },
                { "style": "F", "description": "Full Date, Short Time", "example_output": "Tuesday, April 20, 2021 at 16:20" },
                { "style": "s", "description": "Short Date, Short Time", "example_output": "20/04/2021, 16:20" },
                { "style": "S", "description": "Short Date, Medium Time", "example_output": "20/04/2021, 16:20:30" },
                { "style": "R", "description": "Relative Time", "example_output": "in 5 minutes / 4 years ago" }
            ],
            "guild_navigation_links": [
                { "syntax": "<id:customize>", "target": "Channels & Roles (Onboarding Customize tab)" },
                { "syntax": "<id:browse>", "target": "Browse Channels tab" },
                { "syntax": "<id:guide>", "target": "Server Guide tab" },
                { "syntax": "<id:linked-roles>", "target": "Linked Roles tab" }
            ],
            "markdown_syntax": {
                "headings": "# H1, ## H2, ### H3 (must be at start of line)",
                "subtext": "-# Small muted subtext line (must be at start of line)",
                "emphasis": "*italic*, **bold**, ***bold italic***, __underline__, ~~strikethrough~~",
                "masked_links": "[Display Text](https://example.com) — wrap URL in <https://example.com> to suppress link embed preview",
                "spoilers": "||hidden spoiler text||",
                "code": "`inline code` and ```rust\\ncode block\\n```",
                "quotes": "> single-line quote, >>> multi-line quote until end of message",
                "lists": "- bullet item or 1. numbered item (2-space indentation for nested lists)"
            },
            "allowed_mentions_tip": "Use allowed_mentions: { \"parse\": [] } in send_message/execute_webhook to display <@USER_ID> or <@&ROLE_ID> mentions visually WITHOUT pinging users."
        }))
    }

    #[tool(description = "Get the official Discord Signed Attachment CDN URLs & Uploading Files guide (ex/is/hm signatures, URL expiration, refreshing, multipart/form-data files[n] + payload_json, attachment:// references, and how to attach files in send_message/edit_message/execute_webhook/start_thread_without_message). Optionally pass inspect_cdn_url to decode a signed URL's expiry.")]
    async fn get_attachment_and_cdn_guide(
        &self,
        Parameters(params): Parameters<AttachmentCdnGuideParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Some(url) = params.inspect_cdn_url {
            return match inspect_signed_cdn_url(&url) {
                Ok(v) => ok_json(&v),
                Err(e) => err_result(e),
            };
        }

        ok_json(&json!({
            "signed_attachment_cdn_urls": {
                "reference_url": "https://docs.discord.com/developers/reference#signed-attachment-cdn-urls",
                "query_parameters": {
                    "ex": "Hexadecimal Unix timestamp when the signed URL expires (~24 hours after issue).",
                    "is": "Hexadecimal Unix timestamp when the signed URL was issued.",
                    "hm": "HMAC signature valid until the `ex` expiration timestamp."
                },
                "rules_and_best_practices": [
                    "Attachment URLs returned in REST/Gateway payloads are freshly signed at the moment of receipt and expire after ~24 hours.",
                    "NEVER store raw signed attachment CDN URLs in a database for long-term use — they will return 404/expired after ~24h.",
                    "Instead, persist `channel_id` and `message_id` and re-fetch the message via `get_message` whenever you need a freshly signed attachment URL.",
                    "When passing an attachment CDN URL back into Discord API fields (such as an embed image `url` or webhook `avatar_url`), you may pass the base CDN URL WITHOUT query parameters and Discord will render/refresh it automatically.",
                    "Standard non-attachment Discord CDN endpoints (user avatars, guild icons/banners, emojis, stickers) are unsigned and do NOT expire.",
                    "Call this tool with `inspect_cdn_url` to decode any signed attachment URL's `ex`/`is` hex timestamps and check remaining validity."
                ]
            },
            "uploading_files": {
                "reference_url": "https://docs.discord.com/developers/reference#uploading-files",
                "protocol_details": {
                    "content_type": "multipart/form-data",
                    "payload_field": "payload_json (application/json) containing message fields and `attachments` metadata array ([{id: 0, filename, description?}])",
                    "file_fields": "files[0], files[1], ..., files[n] matching each attachment's integer `id` placeholder",
                    "limits": "Up to 10 attachments per message; 20 MiB default baseline per file (higher in Boosted servers)."
                },
                "mcp_tools_supporting_files": [
                    "send_message (files: [...])",
                    "edit_message (files: [...] and/or attachments: [...] to retain or clear existing attachments)",
                    "execute_webhook (files: [...])",
                    "start_thread_without_message (files: [...] for Forum/Media channel posts)"
                ],
                "file_attachment_input_modes": {
                    "content_text": "Pass plain UTF-8 text directly (great for .md, .txt, .json, .csv, logs, code snippets).",
                    "file_path": "Read raw bytes from a local file path on disk.",
                    "content_base64": "Pass base64-encoded binary bytes (raw base64 or data URI) for images/PDFs/archives.",
                    "spoiler": "Set `spoiler: true` (or prefix filename with `SPOILER_`) to hide behind a click-to-reveal spoiler.",
                    "description": "Optional accessibility alt-text (up to 1024 characters)."
                },
                "referencing_uploaded_files": {
                    "in_embeds": "Set embed.image.url or embed.thumbnail.url to `attachment://<filename>` (matching the uploaded filename exactly).",
                    "in_components_v2": "When flags=32768 (IS_COMPONENTS_V2), uploaded attachments are NOT auto-displayed; reference them via `attachment://<filename>` inside File (type 13), MediaGallery (type 12), or Thumbnail (type 11) components."
                }
            }
        }))
    }

    #[tool(description = "Get the official Discord Components guide (Components v1 & Components v2 with IS_COMPONENTS_V2=32768, all component type IDs 1–17, constraints, copy-paste JSON examples, and handling INTERACTION_CREATE clicks). Optional section: 'all', 'v1', 'v2', 'types', or 'examples'.")]
    async fn get_components_guide(
        &self,
        Parameters(params): Parameters<ComponentsGuideParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let sec = params
            .section
            .as_deref()
            .unwrap_or("all")
            .trim()
            .to_ascii_lowercase();

        let v1_info = json!({
            "summary": "Classic message components (no special flag required). Top-level components MUST be Action Rows (type 1), max 5 Action Rows per message.",
            "rules": [
                "Each Action Row (type 1) holds EITHER up to 5 Buttons (type 2) OR 1 Select Menu (types 3, 5, 6, 7, 8).",
                "Works alongside traditional top-level `content`, `embeds`, `poll`, `sticker_ids`, and automatic attachment rendering.",
                "Non-link interactive components require a unique `custom_id` (1-100 chars) per message; Link buttons (style=5) use `url` instead of `custom_id`."
            ],
            "button_styles": {
                "1": "Primary (Blurple, requires custom_id)",
                "2": "Secondary (Grey, requires custom_id)",
                "3": "Success (Green, requires custom_id)",
                "4": "Danger (Red, requires custom_id)",
                "5": "Link (Grey external link, requires url, no custom_id, no INTERACTION_CREATE event)",
                "6": "Premium (Blurple SKU purchase button, requires sku_id)"
            }
        });

        let v2_info = json!({
            "flag_name": "IS_COMPONENTS_V2",
            "flag_value": 32768,
            "flag_shift": "1 << 15",
            "summary": "Unified layout-tree messaging system replacing legacy content/embeds with composable Layout + Content + Interactive components.",
            "strict_rules": [
                "Set `flags: 32768` (or bitwise OR with other flags like SUPPRESS_NOTIFICATIONS=4096) in `send_message` or `execute_webhook` (application-owned webhooks only).",
                "IRREVERSIBLE: Once a message is sent with IS_COMPONENTS_V2 (32768), that flag CANNOT be removed when editing the message.",
                "DISABLES legacy fields: `content`, `embeds`, `poll`, and `sticker_ids` MUST be omitted/empty when flags includes 32768.",
                "Maximum 40 total components in a message (counting both top-level and nested children); up to 4,000 total characters across all TextDisplay components.",
                "File attachments are NOT auto-rendered in Components v2 — display them explicitly with `attachment://<filename>` inside File (type 13), MediaGallery (type 12), or Thumbnail (type 11).",
                "Top-level components can be ActionRow (1), Section (9), TextDisplay (10), MediaGallery (12), File (13), Separator (14), or Container (17)."
            ]
        });

        let types_table = json!([
            { "type": 1, "name": "ActionRow", "category": "Layout", "fields": "components: [Button (up to 5) OR 1 SelectMenu]" },
            { "type": 2, "name": "Button", "category": "Interactive", "fields": "style (1-6), label?, emoji?, custom_id? (styles 1-4), url? (style 5), disabled?" },
            { "type": 3, "name": "StringSelect", "category": "Interactive", "fields": "custom_id, options: [{label, value, description?, emoji?, default?}], placeholder?, min_values?, max_values?, disabled?" },
            { "type": 4, "name": "TextInput", "category": "Interactive (Modals only)", "fields": "custom_id, style (1=Short, 2=Paragraph), label, min_length?, max_length?, required?, value?, placeholder?" },
            { "type": 5, "name": "UserSelect", "category": "Interactive", "fields": "custom_id, placeholder?, default_values?, min_values?, max_values?, disabled?" },
            { "type": 6, "name": "RoleSelect", "category": "Interactive", "fields": "custom_id, placeholder?, default_values?, min_values?, max_values?, disabled?" },
            { "type": 7, "name": "MentionableSelect", "category": "Interactive", "fields": "custom_id, placeholder?, default_values?, min_values?, max_values?, disabled?" },
            { "type": 8, "name": "ChannelSelect", "category": "Interactive", "fields": "custom_id, channel_types?: [int], placeholder?, default_values?, min_values?, max_values?, disabled?" },
            { "type": 9, "name": "Section", "category": "Layout (v2)", "fields": "components: [1-3 TextDisplay], accessory: Thumbnail (11) OR Button (2)" },
            { "type": 10, "name": "TextDisplay", "category": "Content (v2)", "fields": "content: markdown string (supports mentions, timestamps, headings, etc.)" },
            { "type": 11, "name": "Thumbnail", "category": "Content (v2, Section accessory only)", "fields": "media: { url: 'https://...' or 'attachment://file.png' }, description?, spoiler?" },
            { "type": 12, "name": "MediaGallery", "category": "Content (v2)", "fields": "items: [1-10 { media: { url }, description?, spoiler? }]" },
            { "type": 13, "name": "File", "category": "Content (v2)", "fields": "file: { url: 'attachment://<filename>' }, spoiler?" },
            { "type": 14, "name": "Separator", "category": "Layout (v2)", "fields": "divider?: bool (default true), spacing?: 1 (small) | 2 (large)" },
            { "type": 17, "name": "Container", "category": "Layout (v2)", "fields": "accent_color?: RGB int (0-16777215), spoiler?: bool, components: [ActionRow|Section|TextDisplay|MediaGallery|File|Separator]" }
        ]);

        let examples = json!({
            "v1_buttons_and_select": {
                "tool": "send_message",
                "arguments": {
                    "channel_id": "<CHANNEL_ID>",
                    "content": "Choose an action or category:",
                    "components": [
                        {
                            "type": 1,
                            "components": [
                                { "type": 2, "style": 1, "label": "Approve", "custom_id": "btn_approve" },
                                { "type": 2, "style": 4, "label": "Reject", "custom_id": "btn_reject" },
                                { "type": 2, "style": 5, "label": "Docs", "url": "https://docs.discord.com/developers/components/overview" }
                            ]
                        },
                        {
                            "type": 1,
                            "components": [
                                {
                                    "type": 3,
                                    "custom_id": "select_topic",
                                    "placeholder": "Pick a topic...",
                                    "options": [
                                        { "label": "General Support", "value": "support", "description": "Get help from staff" },
                                        { "label": "Bug Report", "value": "bug", "description": "Report an issue" }
                                    ]
                                }
                            ]
                        }
                    ]
                }
            },
            "v2_rich_container_with_file": {
                "tool": "send_message",
                "arguments": {
                    "channel_id": "<CHANNEL_ID>",
                    "flags": 32768,
                    "files": [
                        { "filename": "summary.md", "content_text": "# Server Report\\nAll systems healthy." }
                    ],
                    "components": [
                        {
                            "type": 17,
                            "accent_color": 5793266,
                            "components": [
                                {
                                    "type": 9,
                                    "components": [
                                        { "type": 10, "content": "## Server Status Dashboard\\nAll services are operational." }
                                    ],
                                    "accessory": {
                                        "type": 2,
                                        "style": 5,
                                        "label": "Open Docs",
                                        "url": "https://docs.discord.com"
                                    }
                                },
                                { "type": 14, "divider": true, "spacing": 1 },
                                {
                                    "type": 13,
                                    "file": { "url": "attachment://summary.md" }
                                },
                                {
                                    "type": 10,
                                    "content": "-# Generated automatically • <t:1797650000:R>"
                                }
                            ]
                        }
                    ]
                }
            },
            "handling_button_clicks": "Subscribe to INTERACTION_CREATE via `subscribe_gateway_events` to observe interactive button/select clicks (note: acknowledging an interaction requires responding within 3 seconds)."
        });

        match sec.as_str() {
            "v1" => ok_json(&json!({ "reference_url": "https://docs.discord.com/developers/components/overview", "components_v1": v1_info })),
            "v2" => ok_json(&json!({ "reference_url": "https://docs.discord.com/developers/components/overview", "components_v2": v2_info })),
            "types" => ok_json(&json!({ "reference_url": "https://docs.discord.com/developers/components/reference", "component_types": types_table })),
            "examples" => ok_json(&json!({ "reference_url": "https://docs.discord.com/developers/components/overview", "examples": examples })),
            "all" => {
                let mut out = Map::new();
                out.insert(
                    "reference_url".into(),
                    Value::String("https://docs.discord.com/developers/components/overview".into()),
                );
                out.insert("components_v1".into(), v1_info);
                out.insert("components_v2".into(), v2_info);
                out.insert("component_types".into(), types_table);
                out.insert("examples".into(), examples);
                ok_json(&Value::Object(out))
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid section '{other}'. Expected 'all', 'v1', 'v2', 'types', or 'examples'."
            ))),
        }
    }

    #[tool(description = "Get the complete reference guide to ALL Discord Gateway v10 Receive Events, Send Events (opcodes), required Gateway Intents (including Privileged Intents), and discord-mcp synthetic lifecycle events. Supports filtering by category, intent (or 'NONE'), or event_name substring.")]
    async fn get_gateway_events_guide(
        &self,
        Parameters(params): Parameters<GatewayEventsGuideParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let cat_filter = params
            .category
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty() && s != "all");
        let intent_filter = params
            .intent
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());
        let name_filter = params
            .event_name
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());

        if let Some(ref cat) = cat_filter {
            const VALID_CATS: &[&str] = &[
                "lifecycle",
                "send_events",
                "guilds",
                "channels_threads",
                "messages_reactions_polls",
                "members_moderation",
                "automod",
                "voice_stage_expressions",
                "events_invites_webhooks",
                "interactions_apps_monetization",
                "mcp_synthetic",
            ];
            if !VALID_CATS.contains(&cat.as_str()) {
                return err_result(DiscordError::Validation(format!(
                    "Invalid category '{cat}'. Expected one of: all, {}.",
                    VALID_CATS.join(", ")
                )));
            }
        }

        let matched: Vec<&GatewayEventDoc> = ALL_GATEWAY_EVENTS
            .iter()
            .filter(|ev| {
                if let Some(ref cat) = cat_filter {
                    if ev.category != cat.as_str() {
                        return false;
                    }
                }
                if let Some(ref intent) = intent_filter {
                    if intent == "NONE" {
                        if !ev.intents.is_empty() {
                            return false;
                        }
                    } else if intent == "MESSAGE_CONTENT" {
                        if !matches!(
                            ev.name,
                            "MESSAGE_CREATE" | "MESSAGE_UPDATE" | "AUTO_MODERATION_ACTION_EXECUTION"
                        ) {
                            return false;
                        }
                    } else if !ev.intents.iter().any(|i| *i == intent.as_str()) {
                        return false;
                    }
                }
                if let Some(ref needle) = name_filter {
                    if !ev.name.contains(needle.as_str()) {
                        return false;
                    }
                }
                true
            })
            .collect();

        ok_json(&json!({
            "reference_url": "https://docs.discord.com/developers/events/gateway-events",
            "total_catalog_events": ALL_GATEWAY_EVENTS.len(),
            "matched_count": matched.len(),
            "filters_applied": {
                "category": cat_filter.unwrap_or_else(|| "all".into()),
                "intent": intent_filter,
                "event_name": name_filter
            },
            "how_to_subscribe": "Pass any receive or mcp_synthetic event name(s) in `event_types` to `subscribe_gateway_events` (with optional `guild_id` / `channel_id`), then call `poll_gateway_events` (with `wait_timeout_secs` up to 30s).",
            "events": matched,
            "intents_reference": ALL_INTENTS
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspects_signed_discord_cdn_url() {
        let url = "https://cdn.discordapp.com/attachments/1012345678900020080/1234567891233211234/my_image.png?ex=65d903de&is=65c68ede&hm=2481f30dd67f503f54d020ae3b5533b9987fae4e55f2b4e3926e08a3fa3ee24f";
        let res = inspect_signed_cdn_url(url).unwrap();
        assert_eq!(res["is_signed"], json!(true));
        assert_eq!(
            res["base_url_without_query"],
            json!("https://cdn.discordapp.com/attachments/1012345678900020080/1234567891233211234/my_image.png")
        );
        assert_eq!(res["parameters"]["ex_unix"], json!(0x65d903de_i64));
        assert_eq!(res["parameters"]["is_unix"], json!(0x65c68ede_i64));
        assert_eq!(res["is_expired"], json!(true));
    }

    #[test]
    fn generates_all_nine_timestamp_styles() {
        let out = format_discord_timestamps(1797650000);
        assert_eq!(out["tags"]["R_relative_time"], json!("<t:1797650000:R>"));
        assert_eq!(out["tags"]["s_short_date_short_time"], json!("<t:1797650000:s>"));
        assert_eq!(out["tags"]["S_short_date_medium_time"], json!("<t:1797650000:S>"));
    }

    #[test]
    fn gateway_events_catalog_has_no_duplicates_and_covers_core_events() {
        let mut names = std::collections::HashSet::new();
        for ev in ALL_GATEWAY_EVENTS {
            assert!(names.insert(ev.name), "Duplicate gateway event: {}", ev.name);
        }
        for required in [
            "READY",
            "RESUMED",
            "RECONNECT",
            "INVALID_SESSION",
            "MESSAGE_CREATE",
            "MESSAGE_POLL_VOTE_ADD",
            "INTERACTION_CREATE",
            "AUTO_MODERATION_ACTION_EXECUTION",
            "GUILD_SOUNDBOARD_SOUND_CREATE",
            "VOICE_CHANNEL_EFFECT_SEND",
            "ENTITLEMENT_CREATE",
            "SUBSCRIPTION_CREATE",
            "GATEWAY_RECONNECT",
        ] {
            assert!(names.contains(required), "Missing gateway event {required}");
        }
    }
}
