use rmcp::{
    ServerHandler,
    handler::server::router::tool::ToolRouter,
    model::{Implementation, ServerCapabilities, ServerConfig},
    tool_handler,
};

use crate::client::DiscordClient;
use crate::gateway::GatewayManager;

#[derive(Clone)]
pub struct DiscordMcpServer {
    pub(crate) client: DiscordClient,
    pub(crate) gateway: GatewayManager,
    pub tool_router: ToolRouter<Self>,
}

impl DiscordMcpServer {
    pub fn new(client: DiscordClient) -> Self {
        let gateway = GatewayManager::new(client.clone());
        let tool_router = Self::bot_tools()
            + Self::guild_tools()
            + Self::channel_tools()
            + Self::message_tools()
            + Self::thread_tools()
            + Self::role_tools()
            + Self::member_tools()
            + Self::automod_tools()
            + Self::invites_webhooks_tools()
            + Self::events_voice_tools()
            + Self::expression_tools()
            + Self::admin_apps_tools()
            + Self::gateway_tools()
            + Self::guide_tools()
            + Self::interaction_tools();

        Self {
            client,
            gateway,
            tool_router,
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for DiscordMcpServer {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new("discord-mcp", env!("CARGO_PKG_VERSION"));
        info.instructions = Some(
            concat!(
                "Discord Bot API v10 MCP Server for setting up, managing, moderating, and interacting with Discord servers.\n\n",
                "Key Discord Bot constraints to keep in mind:\n",
                "1. Reference & helper tools: call `get_discord_bot_capabilities` (bot limits & permission bitfield encoder/decoder), `get_message_formatting_guide` (mentions, Markdown, 9 timestamp styles, guild navigation), `get_attachment_and_cdn_guide` (signed CDN URLs & multipart file uploads + URL expiry inspector), `get_components_guide` (Components v1 & v2 with IS_COMPONENTS_V2=32768), and `get_gateway_events_guide` (all Discord Gateway v10 Receive/Send events & required intents).\n",
                "2. Bots CANNOT join servers via invite links (humans must invite via OAuth2), search guild messages natively (paginate list_messages per channel instead), manage friends/Group DMs, edit other users' messages, modify Nitro/vanity URLs, or stream voice audio over REST.\n",
                "3. Role hierarchy: a bot can only edit/delete roles or moderate members whose highest role sits strictly below the bot's own highest role.\n",
                "4. Pinning/unpinning messages requires the dedicated PIN_MESSAGES permission (split from MANAGE_MESSAGES on Jan 12, 2026).\n",
                "5. Reading other users' guild message content requires the Message Content privileged intent; listing all guild members requires the Server Members privileged intent.\n",
                "6. For real-time Discord events (MESSAGE_CREATE, INTERACTION_CREATE, MESSAGE_REACTION_ADD, GUILD_MEMBER_ADD, etc.), call subscribe_gateway_events (auto-connects with heartbeating and Op 7 Reconnect / Op 6 Resume) and poll_gateway_events (up to 30s long-poll). For slash commands and button/select clicks, enable configure_interaction_auto_defer so interactions don't hit Discord's 3-second timeout, then reply with manage_interaction_response or manage_interaction_followup (or respond immediately with respond_to_interaction).\n",
                "7. Always supply audit_log_reason on administrative actions so server admins can trace AI agent changes in the Audit Log."
            )
            .to_string(),
        );
        info
    }
}
