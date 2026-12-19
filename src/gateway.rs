use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::{Mutex, Notify, mpsc};
use tokio::task::JoinHandle;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tracing::{debug, info, warn};

use crate::client::DiscordClient;
use crate::error::DiscordError;

const GLOBAL_BUFFER_CAPACITY: usize = 1000;
const DEFAULT_SUBSCRIPTION_CAPACITY: usize = 250;
const MAX_SUBSCRIPTION_CAPACITY: usize = 2000;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct IntentInfo {
    pub name: &'static str,
    pub bit: u32,
    pub value: u32,
    pub privileged: bool,
    pub events: &'static [&'static str],
}

/// Complete Discord Gateway v10 Intents bitflag table.
pub const ALL_INTENTS: &[IntentInfo] = &[
    IntentInfo {
        name: "GUILDS",
        bit: 0,
        value: 1 << 0,
        privileged: false,
        events: &[
            "GUILD_CREATE",
            "GUILD_UPDATE",
            "GUILD_DELETE",
            "GUILD_ROLE_CREATE",
            "GUILD_ROLE_UPDATE",
            "GUILD_ROLE_DELETE",
            "CHANNEL_CREATE",
            "CHANNEL_UPDATE",
            "CHANNEL_DELETE",
            "CHANNEL_PINS_UPDATE",
            "THREAD_CREATE",
            "THREAD_UPDATE",
            "THREAD_DELETE",
            "THREAD_LIST_SYNC",
            "THREAD_MEMBER_UPDATE",
            "THREAD_MEMBERS_UPDATE",
            "STAGE_INSTANCE_CREATE",
            "STAGE_INSTANCE_UPDATE",
            "STAGE_INSTANCE_DELETE",
        ],
    },
    IntentInfo {
        name: "GUILD_MEMBERS",
        bit: 1,
        value: 1 << 1,
        privileged: true,
        events: &[
            "GUILD_MEMBER_ADD",
            "GUILD_MEMBER_UPDATE",
            "GUILD_MEMBER_REMOVE",
            "THREAD_MEMBERS_UPDATE",
        ],
    },
    IntentInfo {
        name: "GUILD_MODERATION",
        bit: 2,
        value: 1 << 2,
        privileged: false,
        events: &[
            "GUILD_AUDIT_LOG_ENTRY_CREATE",
            "GUILD_BAN_ADD",
            "GUILD_BAN_REMOVE",
        ],
    },
    IntentInfo {
        name: "GUILD_EXPRESSIONS",
        bit: 3,
        value: 1 << 3,
        privileged: false,
        events: &[
            "GUILD_EMOJIS_UPDATE",
            "GUILD_STICKERS_UPDATE",
            "GUILD_SOUNDBOARD_SOUND_CREATE",
            "GUILD_SOUNDBOARD_SOUND_UPDATE",
            "GUILD_SOUNDBOARD_SOUND_DELETE",
            "GUILD_SOUNDBOARD_SOUNDS_UPDATE",
        ],
    },
    IntentInfo {
        name: "GUILD_INTEGRATIONS",
        bit: 4,
        value: 1 << 4,
        privileged: false,
        events: &[
            "GUILD_INTEGRATIONS_UPDATE",
            "INTEGRATION_CREATE",
            "INTEGRATION_UPDATE",
            "INTEGRATION_DELETE",
        ],
    },
    IntentInfo {
        name: "GUILD_WEBHOOKS",
        bit: 5,
        value: 1 << 5,
        privileged: false,
        events: &["WEBHOOKS_UPDATE"],
    },
    IntentInfo {
        name: "GUILD_INVITES",
        bit: 6,
        value: 1 << 6,
        privileged: false,
        events: &["INVITE_CREATE", "INVITE_DELETE"],
    },
    IntentInfo {
        name: "GUILD_VOICE_STATES",
        bit: 7,
        value: 1 << 7,
        privileged: false,
        events: &["VOICE_STATE_UPDATE", "VOICE_CHANNEL_EFFECT_SEND"],
    },
    IntentInfo {
        name: "GUILD_PRESENCES",
        bit: 8,
        value: 1 << 8,
        privileged: true,
        events: &["PRESENCE_UPDATE"],
    },
    IntentInfo {
        name: "GUILD_MESSAGES",
        bit: 9,
        value: 1 << 9,
        privileged: false,
        events: &[
            "MESSAGE_CREATE",
            "MESSAGE_UPDATE",
            "MESSAGE_DELETE",
            "MESSAGE_DELETE_BULK",
        ],
    },
    IntentInfo {
        name: "GUILD_MESSAGE_REACTIONS",
        bit: 10,
        value: 1 << 10,
        privileged: false,
        events: &[
            "MESSAGE_REACTION_ADD",
            "MESSAGE_REACTION_REMOVE",
            "MESSAGE_REACTION_REMOVE_ALL",
            "MESSAGE_REACTION_REMOVE_EMOJI",
        ],
    },
    IntentInfo {
        name: "GUILD_MESSAGE_TYPING",
        bit: 11,
        value: 1 << 11,
        privileged: false,
        events: &["TYPING_START"],
    },
    IntentInfo {
        name: "DIRECT_MESSAGES",
        bit: 12,
        value: 1 << 12,
        privileged: false,
        events: &[
            "MESSAGE_CREATE",
            "MESSAGE_UPDATE",
            "MESSAGE_DELETE",
            "CHANNEL_PINS_UPDATE",
        ],
    },
    IntentInfo {
        name: "DIRECT_MESSAGE_REACTIONS",
        bit: 13,
        value: 1 << 13,
        privileged: false,
        events: &[
            "MESSAGE_REACTION_ADD",
            "MESSAGE_REACTION_REMOVE",
            "MESSAGE_REACTION_REMOVE_ALL",
            "MESSAGE_REACTION_REMOVE_EMOJI",
        ],
    },
    IntentInfo {
        name: "DIRECT_MESSAGE_TYPING",
        bit: 14,
        value: 1 << 14,
        privileged: false,
        events: &["TYPING_START"],
    },
    IntentInfo {
        name: "MESSAGE_CONTENT",
        bit: 15,
        value: 1 << 15,
        privileged: true,
        events: &[],
    },
    IntentInfo {
        name: "GUILD_SCHEDULED_EVENTS",
        bit: 16,
        value: 1 << 16,
        privileged: false,
        events: &[
            "GUILD_SCHEDULED_EVENT_CREATE",
            "GUILD_SCHEDULED_EVENT_UPDATE",
            "GUILD_SCHEDULED_EVENT_DELETE",
            "GUILD_SCHEDULED_EVENT_USER_ADD",
            "GUILD_SCHEDULED_EVENT_USER_REMOVE",
        ],
    },
    IntentInfo {
        name: "AUTO_MODERATION_CONFIGURATION",
        bit: 20,
        value: 1 << 20,
        privileged: false,
        events: &[
            "AUTO_MODERATION_RULE_CREATE",
            "AUTO_MODERATION_RULE_UPDATE",
            "AUTO_MODERATION_RULE_DELETE",
        ],
    },
    IntentInfo {
        name: "AUTO_MODERATION_EXECUTION",
        bit: 21,
        value: 1 << 21,
        privileged: false,
        events: &["AUTO_MODERATION_ACTION_EXECUTION"],
    },
    IntentInfo {
        name: "GUILD_MESSAGE_POLLS",
        bit: 24,
        value: 1 << 24,
        privileged: false,
        events: &["MESSAGE_POLL_VOTE_ADD", "MESSAGE_POLL_VOTE_REMOVE"],
    },
    IntentInfo {
        name: "DIRECT_MESSAGE_POLLS",
        bit: 25,
        value: 1 << 25,
        privileged: false,
        events: &["MESSAGE_POLL_VOTE_ADD", "MESSAGE_POLL_VOTE_REMOVE"],
    },
];

/// Bitmask of all non-privileged Discord Gateway intents.
pub fn default_non_privileged_intents() -> u32 {
    ALL_INTENTS
        .iter()
        .filter(|i| !i.privileged)
        .fold(0u32, |acc, i| acc | i.value)
}

/// Bitmask of ALL Discord Gateway intents (including privileged intents).
pub fn all_intents_bitmask() -> u32 {
    ALL_INTENTS.iter().fold(0u32, |acc, i| acc | i.value)
}

/// Decodes a Gateway intents bitmask into human-readable intent names.
pub fn decode_intents(bitfield: u32) -> Vec<&'static str> {
    ALL_INTENTS
        .iter()
        .filter(|i| (bitfield & i.value) != 0)
        .map(|i| i.name)
        .collect()
}

/// Parses intent names (`["GUILDS", "GUILD_MESSAGES"]`, `"ALL_NON_PRIVILEGED"`, `"ALL"`)
/// or numeric strings into a u32 bitmask.
pub fn parse_intents(names: &[String]) -> Result<u32, DiscordError> {
    let mut mask = 0u32;
    for raw in names {
        let token = raw.trim().to_ascii_uppercase();
        if token.is_empty() {
            continue;
        }
        if let Ok(num) = token.parse::<u32>() {
            mask |= num;
            continue;
        }
        match token.as_str() {
            "ALL_NON_PRIVILEGED" | "DEFAULT" => mask |= default_non_privileged_intents(),
            "ALL" => mask |= all_intents_bitmask(),
            other => {
                let found = ALL_INTENTS
                    .iter()
                    .find(|i| i.name == other)
                    .ok_or_else(|| {
                        DiscordError::Validation(format!(
                            "Unknown Gateway intent '{other}'. Valid names: GUILDS, GUILD_MEMBERS, GUILD_MODERATION, GUILD_EXPRESSIONS, GUILD_INTEGRATIONS, GUILD_WEBHOOKS, GUILD_INVITES, GUILD_VOICE_STATES, GUILD_PRESENCES, GUILD_MESSAGES, GUILD_MESSAGE_REACTIONS, GUILD_MESSAGE_TYPING, DIRECT_MESSAGES, DIRECT_MESSAGE_REACTIONS, DIRECT_MESSAGE_TYPING, MESSAGE_CONTENT, GUILD_SCHEDULED_EVENTS, AUTO_MODERATION_CONFIGURATION, AUTO_MODERATION_EXECUTION, GUILD_MESSAGE_POLLS, DIRECT_MESSAGE_POLLS, ALL_NON_PRIVILEGED, ALL."
                        ))
                    })?;
                mask |= found.value;
            }
        }
    }
    Ok(mask)
}

/// Infers minimal Gateway intents required for a given set of Discord dispatch event names.
/// Falls back to `default_non_privileged_intents()` if empty or unrecognized.
pub fn infer_intents_for_events(event_types: &[String], include_message_content: bool) -> u32 {
    if event_types.is_empty() {
        let mut mask = default_non_privileged_intents();
        if include_message_content {
            mask |= 1 << 15;
        }
        return mask;
    }
    let mut mask = 0u32;
    for raw in event_types {
        let ev = raw.trim().to_ascii_uppercase();
        for info in ALL_INTENTS {
            if info.events.iter().any(|e| *e == ev) {
                mask |= info.value;
            }
        }
        if include_message_content
            && matches!(ev.as_str(), "MESSAGE_CREATE" | "MESSAGE_UPDATE")
        {
            mask |= 1 << 15; // MESSAGE_CONTENT
        }
    }
    if mask == 0 {
        default_non_privileged_intents()
    } else {
        mask
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CloseCodeAction {
    pub code: u16,
    pub name: &'static str,
    pub explanation: &'static str,
    pub should_reconnect: bool,
    pub clear_session: bool,
}

/// Classifies Discord Gateway WebSocket close codes per the official Gateway documentation.
pub fn classify_close_code(code: u16) -> CloseCodeAction {
    match code {
        4000 => CloseCodeAction {
            code,
            name: "Unknown error",
            explanation: "Discord encountered an unknown gateway error; reconnecting and resuming.",
            should_reconnect: true,
            clear_session: false,
        },
        4001 => CloseCodeAction {
            code,
            name: "Unknown opcode",
            explanation: "Invalid gateway opcode or payload sent; reconnecting.",
            should_reconnect: true,
            clear_session: false,
        },
        4002 => CloseCodeAction {
            code,
            name: "Decode error",
            explanation: "Invalid payload sent to gateway; reconnecting.",
            should_reconnect: true,
            clear_session: false,
        },
        4003 => CloseCodeAction {
            code,
            name: "Not authenticated",
            explanation: "Payload sent before Identify or session invalidated; re-identifying.",
            should_reconnect: true,
            clear_session: true,
        },
        4004 => CloseCodeAction {
            code,
            name: "Authentication failed",
            explanation: "Bot token is invalid. Verify DISCORD_BOT_TOKEN.",
            should_reconnect: false,
            clear_session: true,
        },
        4005 => CloseCodeAction {
            code,
            name: "Already authenticated",
            explanation: "More than one Identify payload sent; reconnecting.",
            should_reconnect: true,
            clear_session: false,
        },
        4007 => CloseCodeAction {
            code,
            name: "Invalid seq",
            explanation: "Sequence number sent during Resume was invalid; starting a fresh session.",
            should_reconnect: true,
            clear_session: true,
        },
        4008 => CloseCodeAction {
            code,
            name: "Rate limited",
            explanation: "Too many gateway payloads sent (120 per 60s limit); reconnecting.",
            should_reconnect: true,
            clear_session: false,
        },
        4009 => CloseCodeAction {
            code,
            name: "Session timed out",
            explanation: "Gateway session timed out; starting a fresh session.",
            should_reconnect: true,
            clear_session: true,
        },
        4010 => CloseCodeAction {
            code,
            name: "Invalid shard",
            explanation: "Invalid shard configuration sent in Identify.",
            should_reconnect: false,
            clear_session: true,
        },
        4011 => CloseCodeAction {
            code,
            name: "Sharding required",
            explanation: "Bot is in too many guilds for a single shard (2500+ guilds).",
            should_reconnect: false,
            clear_session: true,
        },
        4012 => CloseCodeAction {
            code,
            name: "Invalid API version",
            explanation: "Unsupported Gateway API version.",
            should_reconnect: false,
            clear_session: true,
        },
        4013 => CloseCodeAction {
            code,
            name: "Invalid intent(s)",
            explanation: "Invalid Gateway intents bitfield specified.",
            should_reconnect: false,
            clear_session: true,
        },
        4014 => CloseCodeAction {
            code,
            name: "Disallowed intent(s)",
            explanation: "Requested a privileged intent (GUILD_MEMBERS, GUILD_PRESENCES, or MESSAGE_CONTENT) that is not enabled in the Discord Developer Portal.",
            should_reconnect: false,
            clear_session: true,
        },
        1000 | 1001 => CloseCodeAction {
            code,
            name: "Normal / Going Away",
            explanation: "WebSocket closed normally by peer; starting a fresh session.",
            should_reconnect: true,
            clear_session: true,
        },
        _ => CloseCodeAction {
            code,
            name: "WebSocket closed",
            explanation: "Gateway connection closed; reconnecting and attempting to resume.",
            should_reconnect: true,
            clear_session: false,
        },
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GatewayEventRecord {
    pub event_id: u64,
    pub received_at: String,
    pub event_type: String,
    pub sequence: Option<u64>,
    pub guild_id: Option<String>,
    pub channel_id: Option<String>,
    pub data: Value,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GatewayConnectionState {
    Disconnected,
    Connecting,
    Identifying,
    Connected,
    Reconnecting,
    Resuming,
    Failed,
}

#[derive(Debug, Clone)]
pub struct SubscriptionFilter {
    pub event_types: Option<HashSet<String>>,
    pub guild_id: Option<String>,
    pub channel_id: Option<String>,
    pub max_buffer_size: usize,
}

impl SubscriptionFilter {
    pub fn matches(&self, ev: &GatewayEventRecord) -> bool {
        if let Some(ref allowed) = self.event_types {
            if !allowed.is_empty() && !allowed.contains(&ev.event_type) {
                return false;
            }
        }
        if let Some(ref gid) = self.guild_id {
            if ev.guild_id.as_deref() != Some(gid.as_str()) {
                return false;
            }
        }
        if let Some(ref cid) = self.channel_id {
            if ev.channel_id.as_deref() != Some(cid.as_str()) {
                return false;
            }
        }
        true
    }
}

#[derive(Debug)]
struct SubscriptionEntry {
    id: String,
    filter: SubscriptionFilter,
    events: VecDeque<GatewayEventRecord>,
    dropped_count: u64,
    created_at: String,
    notify: Arc<Notify>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubscriptionSummary {
    pub subscription_id: String,
    pub event_types: Vec<String>,
    pub guild_id: Option<String>,
    pub channel_id: Option<String>,
    pub max_buffer_size: usize,
    pub buffered_events: usize,
    pub dropped_count: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InteractionAutoDeferConfig {
    pub enabled: bool,
    pub ephemeral: bool,
    /// `"update"` -> Op callback type 6 (DEFERRED_UPDATE_MESSAGE) for components;
    /// `"reply"` -> Op callback type 5 (DEFERRED_CHANNEL_MESSAGE_WITH_SOURCE) for components.
    pub component_mode: String,
    pub skip_command_names: Vec<String>,
    pub skip_custom_id_prefixes: Vec<String>,
}

impl Default for InteractionAutoDeferConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            ephemeral: false,
            component_mode: "update".to_string(),
            skip_command_names: Vec::new(),
            skip_custom_id_prefixes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GatewayStatusSnapshot {
    pub state: GatewayConnectionState,
    pub intents_bitfield: u32,
    pub intents: Vec<&'static str>,
    pub gateway_url: Option<String>,
    pub resume_gateway_url: Option<String>,
    pub session_id: Option<String>,
    pub last_sequence: Option<u64>,
    pub heartbeat_interval_ms: Option<u64>,
    pub last_heartbeat_latency_ms: Option<u64>,
    pub bot_user: Option<Value>,
    pub connected_guild_count: usize,
    pub events_received: u64,
    pub global_buffer_len: usize,
    pub reconnect_count: u64,
    pub resume_count: u64,
    pub last_close_code: Option<u16>,
    pub last_error: Option<String>,
    pub active_subscriptions: usize,
    pub interaction_auto_defer: InteractionAutoDeferConfig,
}

#[derive(Debug)]
enum GatewayCommand {
    SendJson(Value),
    ForceReconnect { clear_session: bool },
    Disconnect,
}

struct GatewayShared {
    state: GatewayConnectionState,
    intents: u32,
    gateway_url: Option<String>,
    resume_gateway_url: Option<String>,
    session_id: Option<String>,
    last_sequence: Option<u64>,
    heartbeat_interval_ms: Option<u64>,
    last_heartbeat_latency_ms: Option<u64>,
    bot_user: Option<Value>,
    connected_guild_ids: HashSet<String>,
    events_received: u64,
    reconnect_count: u64,
    resume_count: u64,
    last_close_code: Option<u16>,
    last_error: Option<String>,
    global_buffer: VecDeque<GatewayEventRecord>,
    subscriptions: HashMap<String, SubscriptionEntry>,
    auto_defer: InteractionAutoDeferConfig,
    cmd_tx: Option<mpsc::UnboundedSender<GatewayCommand>>,
    task: Option<JoinHandle<()>>,
}

impl Default for GatewayShared {
    fn default() -> Self {
        Self {
            state: GatewayConnectionState::Disconnected,
            intents: 0,
            gateway_url: None,
            resume_gateway_url: None,
            session_id: None,
            last_sequence: None,
            heartbeat_interval_ms: None,
            last_heartbeat_latency_ms: None,
            bot_user: None,
            connected_guild_ids: HashSet::new(),
            events_received: 0,
            reconnect_count: 0,
            resume_count: 0,
            last_close_code: None,
            last_error: None,
            global_buffer: VecDeque::with_capacity(GLOBAL_BUFFER_CAPACITY),
            subscriptions: HashMap::new(),
            auto_defer: InteractionAutoDeferConfig::default(),
            cmd_tx: None,
            task: None,
        }
    }
}

/// Manages a persistent Discord Gateway v10 WebSocket session, automatic heartbeating,
/// Op 7 Reconnect / Op 6 Resume / Op 9 Invalid Session lifecycle handling, and
/// filtered real-time event subscriptions for MCP tools.
#[derive(Clone)]
pub struct GatewayManager {
    client: DiscordClient,
    shared: Arc<Mutex<GatewayShared>>,
    ready_notify: Arc<Notify>,
    global_event_notify: Arc<Notify>,
    next_event_id: Arc<AtomicU64>,
    next_sub_id: Arc<AtomicU64>,
}

impl GatewayManager {
    pub fn new(client: DiscordClient) -> Self {
        Self {
            client,
            shared: Arc::new(Mutex::new(GatewayShared::default())),
            ready_notify: Arc::new(Notify::new()),
            global_event_notify: Arc::new(Notify::new()),
            next_event_id: Arc::new(AtomicU64::new(1)),
            next_sub_id: Arc::new(AtomicU64::new(1)),
        }
    }

    pub async fn status(&self) -> GatewayStatusSnapshot {
        let s = self.shared.lock().await;
        GatewayStatusSnapshot {
            state: s.state.clone(),
            intents_bitfield: s.intents,
            intents: decode_intents(s.intents),
            gateway_url: s.gateway_url.clone(),
            resume_gateway_url: s.resume_gateway_url.clone(),
            session_id: s.session_id.clone(),
            last_sequence: s.last_sequence,
            heartbeat_interval_ms: s.heartbeat_interval_ms,
            last_heartbeat_latency_ms: s.last_heartbeat_latency_ms,
            bot_user: s.bot_user.clone(),
            connected_guild_count: s.connected_guild_ids.len(),
            events_received: s.events_received,
            global_buffer_len: s.global_buffer.len(),
            reconnect_count: s.reconnect_count,
            resume_count: s.resume_count,
            last_close_code: s.last_close_code,
            last_error: s.last_error.clone(),
            active_subscriptions: s.subscriptions.len(),
            interaction_auto_defer: s.auto_defer.clone(),
        }
    }

    pub async fn get_auto_defer_config(&self) -> InteractionAutoDeferConfig {
        self.shared.lock().await.auto_defer.clone()
    }

    pub async fn set_auto_defer_config(
        &self,
        cfg: InteractionAutoDeferConfig,
    ) -> InteractionAutoDeferConfig {
        let mut s = self.shared.lock().await;
        s.auto_defer = cfg.clone();
        cfg
    }

    /// Connects (or reconnects with new intents) to the Discord Gateway v10 WebSocket
    /// and waits up to `wait_ready_secs` for `READY` (or immediate failure).
    pub async fn connect(
        &self,
        intents: u32,
        initial_presence: Option<Value>,
        gateway_url_override: Option<String>,
        wait_ready_secs: u64,
    ) -> Result<GatewayStatusSnapshot, DiscordError> {
        // Ensure rustls has a crypto provider installed for wss://
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        // Discover gateway URL from REST GET /gateway/bot unless explicitly overridden
        let base_ws_url = match gateway_url_override {
            Some(u) if !u.trim().is_empty() => normalize_gateway_url(u.trim()),
            _ => {
                if let Ok(env_url) = std::env::var("DISCORD_GATEWAY_URL") {
                    if !env_url.trim().is_empty() {
                        normalize_gateway_url(env_url.trim())
                    } else {
                        self.fetch_gateway_bot_url().await?
                    }
                } else {
                    self.fetch_gateway_bot_url().await?
                }
            }
        };

        // Disconnect any existing gateway loop cleanly first
        self.disconnect().await;

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        {
            let mut s = self.shared.lock().await;
            s.state = GatewayConnectionState::Connecting;
            s.intents = intents;
            s.gateway_url = Some(base_ws_url.clone());
            s.resume_gateway_url = None;
            s.session_id = None;
            s.last_sequence = None;
            s.heartbeat_interval_ms = None;
            s.last_heartbeat_latency_ms = None;
            s.bot_user = None;
            s.connected_guild_ids.clear();
            s.last_close_code = None;
            s.last_error = None;
            s.cmd_tx = Some(cmd_tx);
        }

        let manager = self.clone();
        let token = self.client.token().to_string();
        let handle = tokio::spawn(async move {
            manager
                .run_gateway_loop(base_ws_url, token, intents, initial_presence, cmd_rx)
                .await;
        });

        {
            let mut s = self.shared.lock().await;
            s.task = Some(handle);
        }

        // Wait until READY, Failed, or timeout
        let deadline = Instant::now() + Duration::from_secs(wait_ready_secs.clamp(1, 30));
        loop {
            let snap = self.status().await;
            match snap.state {
                GatewayConnectionState::Connected => return Ok(snap),
                GatewayConnectionState::Failed => {
                    return Err(DiscordError::Api {
                        status: 0,
                        code: snap.last_close_code.map(u64::from),
                        message: snap
                            .last_error
                            .clone()
                            .unwrap_or_else(|| "Discord Gateway connection failed".into()),
                        details: None,
                        hint: snap
                            .last_close_code
                            .map(|c| classify_close_code(c).explanation.to_string()),
                    });
                }
                _ => {}
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(snap);
            }
            let remaining = deadline - now;
            let _ = tokio::time::timeout(
                remaining.min(Duration::from_millis(100)),
                self.ready_notify.notified(),
            )
            .await;
        }
    }

    async fn fetch_gateway_bot_url(&self) -> Result<String, DiscordError> {
        let info = self.client.get("/gateway/bot", None).await?;
        let url = info
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or_else(|| DiscordError::Api {
                status: 500,
                code: None,
                message: "GET /gateway/bot response did not contain a 'url' field".into(),
                details: Some(info.clone()),
                hint: None,
            })?;
        Ok(normalize_gateway_url(url))
    }

    pub async fn disconnect(&self) {
        let (tx, task) = {
            let mut s = self.shared.lock().await;
            (s.cmd_tx.take(), s.task.take())
        };
        if let Some(tx) = tx {
            let _ = tx.send(GatewayCommand::Disconnect);
        }
        if let Some(handle) = task {
            let _ = tokio::time::timeout(Duration::from_secs(3), handle).await;
        }
        let mut s = self.shared.lock().await;
        s.state = GatewayConnectionState::Disconnected;
        s.session_id = None;
        s.resume_gateway_url = None;
        s.last_sequence = None;
        s.cmd_tx = None;
        s.task = None;
    }

    /// Triggers a graceful Reconnect & Resume cycle (or fresh Identify if `fresh_session=true`).
    pub async fn force_reconnect(
        &self,
        fresh_session: bool,
        wait_secs: u64,
    ) -> Result<GatewayStatusSnapshot, DiscordError> {
        let tx = {
            let s = self.shared.lock().await;
            s.cmd_tx.clone()
        };
        let tx = tx.ok_or_else(|| {
            DiscordError::Validation(
                "Gateway is not connected. Call connect_gateway first.".into(),
            )
        })?;

        let prev_restarts = {
            let s = self.shared.lock().await;
            s.reconnect_count + s.resume_count
        };

        tx.send(GatewayCommand::ForceReconnect {
            clear_session: fresh_session,
        })
        .map_err(|_| DiscordError::Config("Gateway background task is no longer running.".into()))?;

        let deadline = Instant::now() + Duration::from_secs(wait_secs.clamp(1, 20));
        loop {
            let snap = self.status().await;
            if snap.state == GatewayConnectionState::Connected
                && (snap.reconnect_count + snap.resume_count) > prev_restarts
            {
                return Ok(snap);
            }
            if snap.state == GatewayConnectionState::Failed {
                return Err(DiscordError::Api {
                    status: 0,
                    code: snap.last_close_code.map(u64::from),
                    message: snap
                        .last_error
                        .unwrap_or_else(|| "Gateway reconnect failed".into()),
                    details: None,
                    hint: None,
                });
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(snap);
            }
            let _ = tokio::time::timeout(
                (deadline - now).min(Duration::from_millis(100)),
                self.ready_notify.notified(),
            )
            .await;
        }
    }

    /// Sends Gateway Op 3 (Presence Update) on the active socket.
    pub async fn send_presence_update(&self, presence: Value) -> Result<(), DiscordError> {
        let tx = {
            let s = self.shared.lock().await;
            s.cmd_tx.clone()
        }
        .ok_or_else(|| {
            DiscordError::Validation(
                "Gateway is not connected. Call connect_gateway first to update bot presence."
                    .into(),
            )
        })?;

        tx.send(GatewayCommand::SendJson(json!({ "op": 3, "d": presence })))
            .map_err(|_| DiscordError::Config("Gateway command channel closed.".into()))
    }

    /// Sends Gateway Op 4 (Update Voice State) to join, move, or leave a voice/stage channel.
    pub async fn send_voice_state_update(&self, payload: Value) -> Result<(), DiscordError> {
        let tx = {
            let s = self.shared.lock().await;
            s.cmd_tx.clone()
        }
        .ok_or_else(|| {
            DiscordError::Validation(
                "Gateway is not connected. Call connect_gateway first to send Op 4 Update Voice State."
                    .into(),
            )
        })?;

        tx.send(GatewayCommand::SendJson(json!({ "op": 4, "d": payload })))
            .map_err(|_| DiscordError::Config("Gateway command channel closed.".into()))
    }

    /// Sends Gateway Op 8 (Request Guild Members) on the active socket.
    pub async fn send_request_guild_members(&self, payload: Value) -> Result<(), DiscordError> {
        let tx = {
            let s = self.shared.lock().await;
            s.cmd_tx.clone()
        }
        .ok_or_else(|| {
            DiscordError::Validation(
                "Gateway is not connected. Call connect_gateway first.".into(),
            )
        })?;

        tx.send(GatewayCommand::SendJson(json!({ "op": 8, "d": payload })))
            .map_err(|_| DiscordError::Config("Gateway command channel closed.".into()))
    }

    /// Creates or replaces a named filtered Gateway event subscription.
    pub async fn subscribe(
        &self,
        subscription_id: Option<String>,
        event_types: Option<Vec<String>>,
        guild_id: Option<String>,
        channel_id: Option<String>,
        max_buffer_size: Option<usize>,
    ) -> SubscriptionSummary {
        let id = match subscription_id {
            Some(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => format!("sub-{}", self.next_sub_id.fetch_add(1, Ordering::SeqCst)),
        };

        let normalized_types = event_types.and_then(|list| {
            let set: HashSet<String> = list
                .into_iter()
                .map(|t| t.trim().to_ascii_uppercase())
                .filter(|t| !t.is_empty())
                .collect();
            if set.is_empty() { None } else { Some(set) }
        });

        let cap = max_buffer_size
            .unwrap_or(DEFAULT_SUBSCRIPTION_CAPACITY)
            .clamp(1, MAX_SUBSCRIPTION_CAPACITY);

        let entry = SubscriptionEntry {
            id: id.clone(),
            filter: SubscriptionFilter {
                event_types: normalized_types,
                guild_id,
                channel_id,
                max_buffer_size: cap,
            },
            events: VecDeque::with_capacity(cap.min(256)),
            dropped_count: 0,
            created_at: Utc::now().to_rfc3339(),
            notify: Arc::new(Notify::new()),
        };

        let summary = entry_to_summary(&entry);
        let mut s = self.shared.lock().await;
        s.subscriptions.insert(id, entry);
        summary
    }

    pub async fn unsubscribe(&self, subscription_id: &str) -> Result<usize, DiscordError> {
        let mut s = self.shared.lock().await;
        if subscription_id.trim() == "*" {
            let count = s.subscriptions.len();
            s.subscriptions.clear();
            return Ok(count);
        }
        if s.subscriptions.remove(subscription_id.trim()).is_some() {
            Ok(1)
        } else {
            Err(DiscordError::Validation(format!(
                "No active subscription found with subscription_id '{}'.",
                subscription_id.trim()
            )))
        }
    }

    pub async fn list_subscriptions(&self) -> Vec<SubscriptionSummary> {
        let s = self.shared.lock().await;
        let mut list: Vec<SubscriptionSummary> =
            s.subscriptions.values().map(entry_to_summary).collect();
        list.sort_by(|a, b| a.subscription_id.cmp(&b.subscription_id));
        list
    }

    /// Polls buffered events from a subscription (or global buffer), optionally long-polling
    /// up to `wait_timeout_secs` if no events are immediately ready.
    pub async fn poll_events(
        &self,
        subscription_id: Option<&str>,
        after_event_id: Option<u64>,
        limit: usize,
        consume: bool,
        wait_timeout_secs: u64,
    ) -> Result<(Vec<GatewayEventRecord>, usize, u64), DiscordError> {
        let max_items = limit.clamp(1, 200);
        let deadline = Instant::now() + Duration::from_secs(wait_timeout_secs.min(30));

        loop {
            let notify_opt = {
                let mut s = self.shared.lock().await;
                if let Some(sub_id) = subscription_id {
                    let sub = s.subscriptions.get_mut(sub_id).ok_or_else(|| {
                        DiscordError::Validation(format!(
                            "Unknown subscription_id '{sub_id}'. Call list_gateway_subscriptions or subscribe_gateway_events first."
                        ))
                    })?;

                    let matched_count = sub
                        .events
                        .iter()
                        .filter(|e| after_event_id.is_none_or(|a| e.event_id > a))
                        .count();

                    if matched_count > 0 || Instant::now() >= deadline {
                        let mut out = Vec::with_capacity(matched_count.min(max_items));
                        if consume {
                            while out.len() < max_items {
                                match sub.events.pop_front() {
                                    Some(ev) => {
                                        if after_event_id.is_none_or(|a| ev.event_id > a) {
                                            out.push(ev);
                                        }
                                    }
                                    None => break,
                                }
                            }
                        } else {
                            for ev in sub.events.iter() {
                                if after_event_id.is_none_or(|a| ev.event_id > a) {
                                    out.push(ev.clone());
                                    if out.len() >= max_items {
                                        break;
                                    }
                                }
                            }
                        }
                        return Ok((out, sub.events.len(), sub.dropped_count));
                    }
                    Some(sub.notify.clone())
                } else {
                    let matched_count = s
                        .global_buffer
                        .iter()
                        .filter(|e| after_event_id.is_none_or(|a| e.event_id > a))
                        .count();
                    if matched_count > 0 || Instant::now() >= deadline {
                        let mut out = Vec::with_capacity(matched_count.min(max_items));
                        if consume {
                            while out.len() < max_items {
                                match s.global_buffer.pop_front() {
                                    Some(ev) => {
                                        if after_event_id.is_none_or(|a| ev.event_id > a) {
                                            out.push(ev);
                                        }
                                    }
                                    None => break,
                                }
                            }
                        } else {
                            for ev in s.global_buffer.iter() {
                                if after_event_id.is_none_or(|a| ev.event_id > a) {
                                    out.push(ev.clone());
                                    if out.len() >= max_items {
                                        break;
                                    }
                                }
                            }
                        }
                        return Ok((out, s.global_buffer.len(), 0));
                    }
                    Some(self.global_event_notify.clone())
                }
            };

            let now = Instant::now();
            if now >= deadline {
                return Ok((Vec::new(), 0, 0));
            }
            if let Some(notify) = notify_opt {
                let _ = tokio::time::timeout(
                    (deadline - now).min(Duration::from_millis(100)),
                    notify.notified(),
                )
                .await;
            }
        }
    }

    async fn push_event(&self, event_type: String, sequence: Option<u64>, data: Value) {
        let guild_id = extract_guild_id(&event_type, &data);
        let channel_id = extract_channel_id(&event_type, &data);
        let record = GatewayEventRecord {
            event_id: self.next_event_id.fetch_add(1, Ordering::SeqCst),
            received_at: Utc::now().to_rfc3339(),
            event_type,
            sequence,
            guild_id,
            channel_id,
            data,
        };

        let mut waiters = Vec::new();
        {
            let mut s = self.shared.lock().await;
            s.events_received += 1;
            if s.global_buffer.len() >= GLOBAL_BUFFER_CAPACITY {
                s.global_buffer.pop_front();
            }
            s.global_buffer.push_back(record.clone());

            for sub in s.subscriptions.values_mut() {
                if sub.filter.matches(&record) {
                    if sub.events.len() >= sub.filter.max_buffer_size {
                        sub.events.pop_front();
                        sub.dropped_count += 1;
                    }
                    sub.events.push_back(record.clone());
                    waiters.push(sub.notify.clone());
                }
            }
        }

        self.global_event_notify.notify_waiters();
        for w in waiters {
            w.notify_waiters();
        }
    }

    async fn run_gateway_loop(
        self,
        base_ws_url: String,
        token: String,
        intents: u32,
        initial_presence: Option<Value>,
        mut cmd_rx: mpsc::UnboundedReceiver<GatewayCommand>,
    ) {
        let mut backoff_secs: u64 = 1;
        let mut should_resume = false;

        loop {
            let connect_url = {
                let mut s = self.shared.lock().await;
                if should_resume {
                    s.state = GatewayConnectionState::Reconnecting;
                    s.resume_gateway_url
                        .clone()
                        .unwrap_or_else(|| base_ws_url.clone())
                } else {
                    s.state = GatewayConnectionState::Connecting;
                    base_ws_url.clone()
                }
            };

            info!(url = %connect_url, should_resume, "Connecting to Discord Gateway");

            let ws_stream = match connect_async(&connect_url).await {
                Ok((stream, _resp)) => {
                    backoff_secs = 1;
                    stream
                }
                Err(e) => {
                    warn!(error = %e, backoff_secs, "Failed to connect to Discord Gateway");
                    {
                        let mut s = self.shared.lock().await;
                        s.last_error = Some(format!("WebSocket connect error: {e}"));
                        s.state = GatewayConnectionState::Reconnecting;
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(backoff_secs)) => {}
                        cmd = cmd_rx.recv() => {
                            if matches!(cmd, None | Some(GatewayCommand::Disconnect)) {
                                break;
                            }
                        }
                    }
                    backoff_secs = (backoff_secs * 2).min(30);
                    continue;
                }
            };

            let (mut ws_tx, mut ws_rx) = ws_stream.split();
            let mut heartbeat_interval_ms: Option<u64> = None;
            let mut next_heartbeat_at: Option<Instant> = None;
            let mut awaiting_heartbeat_ack = false;
            let mut last_heartbeat_sent = Instant::now();
            let mut user_requested_disconnect = false;
            let mut immediate_reconnect = false;

            loop {
                let hb_sleep = async {
                    match next_heartbeat_at {
                        Some(at) => tokio::time::sleep_until(at.into()).await,
                        None => std::future::pending::<()>().await,
                    }
                };

                tokio::select! {
                    _ = hb_sleep => {
                        if awaiting_heartbeat_ack {
                            warn!("Discord Gateway heartbeat ACK missed (zombie connection); reconnecting and resuming");
                            {
                                let mut s = self.shared.lock().await;
                                s.reconnect_count += 1;
                                s.last_error = Some("Heartbeat ACK missed (zombie connection); reconnecting".into());
                            }
                            self.push_event(
                                "GATEWAY_RECONNECT".into(),
                                None,
                                json!({ "reason": "heartbeat_ack_timeout", "resumable": true }),
                            ).await;
                            let _ = ws_tx.send(Message::Close(Some(CloseFrame {
                                code: CloseCode::Library(4000),
                                reason: "Heartbeat ACK timeout".into(),
                            }))).await;
                            should_resume = true;
                            immediate_reconnect = true;
                            break;
                        }

                        let seq = { self.shared.lock().await.last_sequence };
                        let hb = json!({ "op": 1, "d": seq });
                        if let Err(e) = ws_tx.send(Message::Text(hb.to_string().into())).await {
                            warn!(error = %e, "Failed to send Gateway Heartbeat");
                            should_resume = true;
                            break;
                        }
                        awaiting_heartbeat_ack = true;
                        last_heartbeat_sent = Instant::now();
                        if let Some(ms) = heartbeat_interval_ms {
                            next_heartbeat_at = Some(Instant::now() + Duration::from_millis(ms));
                        }
                        debug!(seq = ?seq, "Sent Gateway Heartbeat (Op 1)");
                    }

                    cmd = cmd_rx.recv() => {
                        match cmd {
                            None | Some(GatewayCommand::Disconnect) => {
                                info!("Disconnecting Discord Gateway on request");
                                let _ = ws_tx.send(Message::Close(Some(CloseFrame {
                                    code: CloseCode::Normal,
                                    reason: "Client disconnect".into(),
                                }))).await;
                                user_requested_disconnect = true;
                                break;
                            }
                            Some(GatewayCommand::ForceReconnect { clear_session }) => {
                                info!(clear_session, "Forcing Discord Gateway reconnect");
                                {
                                    let mut s = self.shared.lock().await;
                                    s.reconnect_count += 1;
                                    if clear_session {
                                        s.session_id = None;
                                        s.resume_gateway_url = None;
                                        s.last_sequence = None;
                                    }
                                }
                                self.push_event(
                                    "GATEWAY_RECONNECT".into(),
                                    None,
                                    json!({ "reason": "requested", "resumable": !clear_session }),
                                ).await;
                                let close_code = if clear_session {
                                    CloseCode::Normal
                                } else {
                                    CloseCode::Library(4000)
                                };
                                let _ = ws_tx.send(Message::Close(Some(CloseFrame {
                                    code: close_code,
                                    reason: "Requested reconnect".into(),
                                }))).await;
                                should_resume = !clear_session;
                                immediate_reconnect = true;
                                break;
                            }
                            Some(GatewayCommand::SendJson(payload)) => {
                                if let Err(e) = ws_tx.send(Message::Text(payload.to_string().into())).await {
                                    warn!(error = %e, "Failed to send outbound Gateway payload");
                                    should_resume = true;
                                    break;
                                }
                            }
                        }
                    }

                    incoming = ws_rx.next() => {
                        let msg = match incoming {
                            Some(Ok(m)) => m,
                            Some(Err(e)) => {
                                warn!(error = %e, "Discord Gateway WebSocket read error");
                                {
                                    let mut s = self.shared.lock().await;
                                    s.last_error = Some(format!("WebSocket error: {e}"));
                                    s.reconnect_count += 1;
                                }
                                should_resume = true;
                                break;
                            }
                            None => {
                                warn!("Discord Gateway WebSocket stream ended unexpectedly");
                                {
                                    let mut s = self.shared.lock().await;
                                    s.reconnect_count += 1;
                                }
                                should_resume = true;
                                break;
                            }
                        };

                        match msg {
                            Message::Text(txt) => {
                                let payload: Value = match serde_json::from_str(&txt) {
                                    Ok(v) => v,
                                    Err(e) => {
                                        warn!(error = %e, "Failed to parse Discord Gateway JSON frame");
                                        continue;
                                    }
                                };

                                let op = payload.get("op").and_then(|v| v.as_u64()).unwrap_or(999);
                                let seq = payload.get("s").and_then(|v| v.as_u64());
                                if let Some(s_num) = seq {
                                    self.shared.lock().await.last_sequence = Some(s_num);
                                }

                                match op {
                                    // Op 0: Dispatch
                                    0 => {
                                        let event_name = payload
                                            .get("t")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("UNKNOWN")
                                            .to_string();
                                        let mut data = payload.get("d").cloned().unwrap_or(Value::Null);

                                        if event_name == "INTERACTION_CREATE" {
                                            let defer_cfg = { self.shared.lock().await.auto_defer.clone() };
                                            if defer_cfg.enabled {
                                                if let Some(cb_type) = should_auto_defer(&data, &defer_cfg) {
                                                    if let (Some(iid), Some(itoken)) = (
                                                        data.get("id").and_then(|v| v.as_str()).map(ToString::to_string),
                                                        data.get("token").and_then(|v| v.as_str()).map(ToString::to_string),
                                                    ) {
                                                        let defer_body = if defer_cfg.ephemeral && cb_type == 5 {
                                                            json!({ "type": cb_type, "data": { "flags": 64 } })
                                                        } else {
                                                            json!({ "type": cb_type })
                                                        };
                                                        let http_client = self.client.clone();
                                                        tokio::spawn(async move {
                                                            let path = format!("/interactions/{iid}/{itoken}/callback");
                                                            if let Err(e) = http_client
                                                                .request_unauthenticated(
                                                                    reqwest::Method::POST,
                                                                    &path,
                                                                    None,
                                                                    Some(&defer_body),
                                                                )
                                                                .await
                                                            {
                                                                warn!(interaction_id = %iid, error = %e, "Auto-defer interaction callback failed");
                                                            } else {
                                                                debug!(interaction_id = %iid, callback_type = cb_type, "Auto-deferred Discord interaction");
                                                            }
                                                        });
                                                        if let Some(obj) = data.as_object_mut() {
                                                            obj.insert("_mcp_auto_deferred".into(), json!(true));
                                                            obj.insert("_mcp_auto_defer_callback_type".into(), json!(cb_type));
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        if event_name == "READY" {
                                            let mut s = self.shared.lock().await;
                                            s.state = GatewayConnectionState::Connected;
                                            s.session_id = data.get("session_id").and_then(|v| v.as_str()).map(ToString::to_string);
                                            s.resume_gateway_url = data
                                                .get("resume_gateway_url")
                                                .and_then(|v| v.as_str())
                                                .map(normalize_gateway_url);
                                            s.bot_user = data.get("user").cloned();
                                            s.connected_guild_ids.clear();
                                            if let Some(guilds) = data.get("guilds").and_then(|v| v.as_array()) {
                                                for g in guilds {
                                                    if let Some(id) = g.get("id").and_then(|v| v.as_str()) {
                                                        s.connected_guild_ids.insert(id.to_string());
                                                    }
                                                }
                                            }
                                            s.last_error = None;
                                            info!(session_id = ?s.session_id, guilds = s.connected_guild_ids.len(), "Discord Gateway READY");
                                            self.ready_notify.notify_waiters();
                                        } else if event_name == "RESUMED" {
                                            let mut s = self.shared.lock().await;
                                            s.state = GatewayConnectionState::Connected;
                                            s.resume_count += 1;
                                            s.last_error = None;
                                            info!(session_id = ?s.session_id, "Discord Gateway RESUMED");
                                            self.ready_notify.notify_waiters();
                                        } else if event_name == "GUILD_CREATE" {
                                            if let Some(id) = data.get("id").and_then(|v| v.as_str()) {
                                                self.shared.lock().await.connected_guild_ids.insert(id.to_string());
                                            }
                                        } else if event_name == "GUILD_DELETE" {
                                            if let Some(id) = data.get("id").and_then(|v| v.as_str()) {
                                                self.shared.lock().await.connected_guild_ids.remove(id);
                                            }
                                        }

                                        self.push_event(event_name, seq, data).await;
                                    }

                                    // Op 1: Server-requested Heartbeat
                                    1 => {
                                        let cur_seq = { self.shared.lock().await.last_sequence };
                                        let hb = json!({ "op": 1, "d": cur_seq });
                                        if let Err(e) = ws_tx.send(Message::Text(hb.to_string().into())).await {
                                            warn!(error = %e, "Failed to reply to Op 1 Heartbeat request");
                                            should_resume = true;
                                            break;
                                        }
                                    }

                                    // Op 7: Reconnect (https://docs.discord.com/developers/events/gateway-events#reconnect)
                                    7 => {
                                        info!("Received Discord Gateway Op 7 (Reconnect); closing non-1000 and resuming");
                                        {
                                            let mut s = self.shared.lock().await;
                                            s.reconnect_count += 1;
                                            s.state = GatewayConnectionState::Reconnecting;
                                        }
                                        self.push_event(
                                            "GATEWAY_RECONNECT".into(),
                                            seq,
                                            json!({ "op": 7, "reason": "server_requested_reconnect", "resumable": true }),
                                        ).await;
                                        let _ = ws_tx.send(Message::Close(Some(CloseFrame {
                                            code: CloseCode::Library(4000),
                                            reason: "Reconnect requested by Discord (Op 7)".into(),
                                        }))).await;
                                        should_resume = true;
                                        immediate_reconnect = true;
                                        break;
                                    }

                                    // Op 9: Invalid Session
                                    9 => {
                                        let resumable = payload.get("d").and_then(|v| v.as_bool()).unwrap_or(false);
                                        warn!(resumable, "Received Discord Gateway Op 9 (Invalid Session)");
                                        {
                                            let mut s = self.shared.lock().await;
                                            s.reconnect_count += 1;
                                            s.state = GatewayConnectionState::Reconnecting;
                                            if !resumable {
                                                s.session_id = None;
                                                s.resume_gateway_url = None;
                                                s.last_sequence = None;
                                            }
                                        }
                                        self.push_event(
                                            "GATEWAY_INVALID_SESSION".into(),
                                            seq,
                                            json!({ "op": 9, "resumable": resumable }),
                                        ).await;
                                        let close_code = if resumable {
                                            CloseCode::Library(4000)
                                        } else {
                                            CloseCode::Normal
                                        };
                                        let _ = ws_tx.send(Message::Close(Some(CloseFrame {
                                            code: close_code,
                                            reason: "Invalid Session (Op 9)".into(),
                                        }))).await;
                                        should_resume = resumable;
                                        // Discord spec: wait 1-5 seconds before re-identifying after Op 9
                                        tokio::time::sleep(Duration::from_secs(2)).await;
                                        immediate_reconnect = true;
                                        break;
                                    }

                                    // Op 10: Hello
                                    10 => {
                                        let interval_ms = payload
                                            .get("d")
                                            .and_then(|d| d.get("heartbeat_interval"))
                                            .and_then(|v| v.as_u64())
                                            .unwrap_or(41_250);
                                        heartbeat_interval_ms = Some(interval_ms);
                                        awaiting_heartbeat_ack = false;

                                        // First heartbeat jitter per Discord spec: interval * jitter (0..1)
                                        let jitter_fraction = compute_jitter_fraction();
                                        let first_delay_ms = ((interval_ms as f64) * jitter_fraction)
                                            .max(10.0) as u64;
                                        next_heartbeat_at = Some(Instant::now() + Duration::from_millis(first_delay_ms));

                                        let resume_info = {
                                            let mut s = self.shared.lock().await;
                                            s.heartbeat_interval_ms = Some(interval_ms);
                                            if should_resume {
                                                match (s.session_id.clone(), s.last_sequence) {
                                                    (Some(sid), Some(seq_num)) => {
                                                        s.state = GatewayConnectionState::Resuming;
                                                        Some((sid, seq_num))
                                                    }
                                                    _ => {
                                                        s.state = GatewayConnectionState::Identifying;
                                                        None
                                                    }
                                                }
                                            } else {
                                                s.state = GatewayConnectionState::Identifying;
                                                None
                                            }
                                        };

                                        let auth_payload = if let Some((sid, seq_num)) = resume_info {
                                            info!(session_id = %sid, seq = seq_num, "Sending Gateway Resume (Op 6)");
                                            json!({
                                                "op": 6,
                                                "d": {
                                                    "token": token,
                                                    "session_id": sid,
                                                    "seq": seq_num
                                                }
                                            })
                                        } else {
                                            info!(intents, "Sending Gateway Identify (Op 2)");
                                            let mut d = serde_json::Map::new();
                                            d.insert("token".into(), Value::String(token.clone()));
                                            d.insert("intents".into(), json!(intents));
                                            d.insert("properties".into(), json!({
                                                "os": std::env::consts::OS,
                                                "browser": "discord-mcp",
                                                "device": "discord-mcp"
                                            }));
                                            if let Some(ref pres) = initial_presence {
                                                d.insert("presence".into(), pres.clone());
                                            }
                                            json!({ "op": 2, "d": Value::Object(d) })
                                        };

                                        if let Err(e) = ws_tx.send(Message::Text(auth_payload.to_string().into())).await {
                                            warn!(error = %e, "Failed to send Identify/Resume payload");
                                            break;
                                        }
                                    }

                                    // Op 11: Heartbeat ACK
                                    11 => {
                                        awaiting_heartbeat_ack = false;
                                        let latency = last_heartbeat_sent.elapsed().as_millis() as u64;
                                        self.shared.lock().await.last_heartbeat_latency_ms = Some(latency);
                                        debug!(latency_ms = latency, "Received Gateway Heartbeat ACK (Op 11)");
                                    }

                                    other => {
                                        debug!(op = other, "Ignored unhandled Gateway opcode");
                                    }
                                }
                            }

                            Message::Close(frame) => {
                                let code_num: u16 = frame
                                    .as_ref()
                                    .map(|f| u16::from(f.code))
                                    .unwrap_or(1006);
                                let reason_str = frame
                                    .as_ref()
                                    .map(|f| f.reason.to_string())
                                    .unwrap_or_default();
                                let action = classify_close_code(code_num);
                                warn!(
                                    code = code_num,
                                    name = action.name,
                                    reason = %reason_str,
                                    reconnect = action.should_reconnect,
                                    "Discord Gateway closed by peer"
                                );

                                {
                                    let mut s = self.shared.lock().await;
                                    s.last_close_code = Some(code_num);
                                    if action.clear_session {
                                        s.session_id = None;
                                        s.resume_gateway_url = None;
                                        s.last_sequence = None;
                                    }
                                    if !action.should_reconnect {
                                        s.state = GatewayConnectionState::Failed;
                                        s.last_error = Some(format!(
                                            "Gateway closed with fatal code {} ({}): {} {}",
                                            code_num, action.name, action.explanation, reason_str
                                        ));
                                    } else {
                                        s.reconnect_count += 1;
                                        s.state = GatewayConnectionState::Reconnecting;
                                        s.last_error = Some(format!(
                                            "Gateway closed with code {} ({}); reconnecting",
                                            code_num, action.name
                                        ));
                                    }
                                }

                                self.push_event(
                                    "GATEWAY_DISCONNECTED".into(),
                                    None,
                                    json!({
                                        "code": code_num,
                                        "name": action.name,
                                        "reason": reason_str,
                                        "will_reconnect": action.should_reconnect,
                                        "will_resume": action.should_reconnect && !action.clear_session
                                    }),
                                ).await;

                                if !action.should_reconnect {
                                    self.ready_notify.notify_waiters();
                                    return;
                                }
                                should_resume = !action.clear_session;
                                break;
                            }

                            Message::Ping(data) => {
                                let _ = ws_tx.send(Message::Pong(data)).await;
                            }
                            Message::Pong(_) | Message::Binary(_) | Message::Frame(_) => {}
                        }
                    }
                }
            }

            if user_requested_disconnect {
                let mut s = self.shared.lock().await;
                s.state = GatewayConnectionState::Disconnected;
                self.ready_notify.notify_waiters();
                break;
            }

            if !immediate_reconnect {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(backoff_secs)) => {}
                    cmd = cmd_rx.recv() => {
                        if matches!(cmd, None | Some(GatewayCommand::Disconnect)) {
                            let mut s = self.shared.lock().await;
                            s.state = GatewayConnectionState::Disconnected;
                            break;
                        }
                    }
                }
                backoff_secs = (backoff_secs * 2).min(30);
            }
        }
    }
}

fn should_auto_defer(data: &Value, cfg: &InteractionAutoDeferConfig) -> Option<u8> {
    let interaction_type = data.get("type").and_then(|v| v.as_u64())?;
    match interaction_type {
        // 2 = APPLICATION_COMMAND
        2 => {
            let cmd_name = data
                .get("data")
                .and_then(|d| d.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if cfg
                .skip_command_names
                .iter()
                .any(|s| s.eq_ignore_ascii_case(cmd_name))
            {
                return None;
            }
            Some(5) // DEFERRED_CHANNEL_MESSAGE_WITH_SOURCE
        }
        // 3 = MESSAGE_COMPONENT (Button / Select Menu)
        3 => {
            let custom_id = data
                .get("data")
                .and_then(|d| d.get("custom_id"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if cfg
                .skip_custom_id_prefixes
                .iter()
                .any(|p| !p.is_empty() && custom_id.starts_with(p.as_str()))
            {
                return None;
            }
            if cfg.component_mode.eq_ignore_ascii_case("reply") {
                Some(5) // DEFERRED_CHANNEL_MESSAGE_WITH_SOURCE
            } else {
                Some(6) // DEFERRED_UPDATE_MESSAGE
            }
        }
        // 5 = MODAL_SUBMIT
        5 => {
            let custom_id = data
                .get("data")
                .and_then(|d| d.get("custom_id"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if cfg
                .skip_custom_id_prefixes
                .iter()
                .any(|p| !p.is_empty() && custom_id.starts_with(p.as_str()))
            {
                return None;
            }
            Some(5)
        }
        // 4 = APPLICATION_COMMAND_AUTOCOMPLETE cannot be deferred
        _ => None,
    }
}

fn normalize_gateway_url(raw: &str) -> String {
    let trimmed = raw.trim_end_matches('/');
    if trimmed.contains("v=10") {
        trimmed.to_string()
    } else if trimmed.contains('?') {
        format!("{trimmed}&v=10&encoding=json")
    } else {
        format!("{trimmed}/?v=10&encoding=json")
    }
}

fn compute_jitter_fraction() -> f64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(500_000_000);
    // Range [0.25, 0.75) per Discord spec (0 < jitter < 1)
    0.25 + ((nanos % 500_000) as f64 / 1_000_000.0)
}

fn extract_guild_id(event_type: &str, data: &Value) -> Option<String> {
    if let Some(gid) = data.get("guild_id").and_then(|v| v.as_str()) {
        return Some(gid.to_string());
    }
    if matches!(
        event_type,
        "GUILD_CREATE" | "GUILD_UPDATE" | "GUILD_DELETE"
    ) {
        return data
            .get("id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
    }
    None
}

fn extract_channel_id(event_type: &str, data: &Value) -> Option<String> {
    if let Some(cid) = data.get("channel_id").and_then(|v| v.as_str()) {
        return Some(cid.to_string());
    }
    if matches!(
        event_type,
        "CHANNEL_CREATE"
            | "CHANNEL_UPDATE"
            | "CHANNEL_DELETE"
            | "THREAD_CREATE"
            | "THREAD_UPDATE"
            | "THREAD_DELETE"
    ) {
        return data
            .get("id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
    }
    None
}

fn entry_to_summary(entry: &SubscriptionEntry) -> SubscriptionSummary {
    let mut types: Vec<String> = entry
        .filter
        .event_types
        .as_ref()
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default();
    types.sort();
    SubscriptionSummary {
        subscription_id: entry.id.clone(),
        event_types: types,
        guild_id: entry.filter.guild_id.clone(),
        channel_id: entry.filter.channel_id.clone(),
        max_buffer_size: entry.filter.max_buffer_size,
        buffered_events: entry.events.len(),
        dropped_count: entry.dropped_count,
        created_at: entry.created_at.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_decodes_gateway_intents() {
        let mask = parse_intents(&[
            "GUILDS".into(),
            "GUILD_MESSAGES".into(),
            "MESSAGE_CONTENT".into(),
        ])
        .unwrap();
        assert_eq!(mask, (1 << 0) | (1 << 9) | (1 << 15));
        let names = decode_intents(mask);
        assert_eq!(names, vec!["GUILDS", "GUILD_MESSAGES", "MESSAGE_CONTENT"]);
    }

    #[test]
    fn infers_intents_from_event_types() {
        let mask = infer_intents_for_events(
            &[
                "MESSAGE_CREATE".into(),
                "AUTO_MODERATION_ACTION_EXECUTION".into(),
            ],
            true,
        );
        assert_ne!(mask & (1 << 9), 0); // GUILD_MESSAGES
        assert_ne!(mask & (1 << 12), 0); // DIRECT_MESSAGES
        assert_ne!(mask & (1 << 15), 0); // MESSAGE_CONTENT
        assert_ne!(mask & (1 << 21), 0); // AUTO_MODERATION_EXECUTION
    }

    #[test]
    fn classifies_fatal_vs_resumable_close_codes() {
        let fatal = classify_close_code(4014);
        assert!(!fatal.should_reconnect);
        assert!(fatal.explanation.contains("privileged intent"));

        let resume = classify_close_code(4000);
        assert!(resume.should_reconnect);
        assert!(!resume.clear_session);

        let invalid_seq = classify_close_code(4007);
        assert!(invalid_seq.should_reconnect);
        assert!(invalid_seq.clear_session);
    }

    #[test]
    fn normalizes_gateway_urls() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg"),
            "wss://gateway.discord.gg/?v=10&encoding=json"
        );
        assert_eq!(
            normalize_gateway_url("wss://gateway-us-east1-b.discord.gg/?v=10&encoding=json"),
            "wss://gateway-us-east1-b.discord.gg/?v=10&encoding=json"
        );
    }
}
