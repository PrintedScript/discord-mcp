use serde_json::{Value, json};

use crate::gateway::ALL_INTENTS;
use crate::permissions::ALL_PERMISSIONS;

/// Returns a structured reference document grounded in the Discord Developer Documentation
/// explaining what a Discord Bot CAN and CANNOT do, channel types, privileged intents,
/// and permission bitflags.
pub fn bot_capabilities_guide() -> Value {
    json!({
        "api_version": "v10",
        "documentation_url": "https://discord.com/developers/docs/intro",
        "what_a_bot_can_do": {
            "bot_identity": [
                "Inspect own user & OAuth2 application metadata (get_bot_info)",
                "Update own username, avatar, and banner (modify_bot_profile)",
                "List joined guilds (list_bot_guilds) and leave guilds (leave_guild)"
            ],
            "server_setup_and_management": [
                "Inspect guild details, public previews, vanity URL (read-only), and Audit Logs",
                "Create a new guild ONLY if the bot is currently in fewer than 10 guilds",
                "Modify guild settings (name, description, verification, content filter, system/rules/updates/safety channels, AFK, locale, features)",
                "Delete a guild ONLY if the bot is the guild owner",
                "Configure Server Widget, Community Welcome Screen, Server Onboarding, and Raid Incident Actions (pause invites/DMs)",
                "Create, sync, modify, and delete Guild Templates; list/delete integrations"
            ],
            "channels_and_permissions": [
                "Create, modify, reorder, categorize, and delete Text, Voice, Category, Announcement, Stage, Forum, and Media channels",
                "Edit and delete role or member channel permission overwrites",
                "Follow Announcement channels into target text channels"
            ],
            "messaging_and_interaction": [
                "Send messages with text, rich embeds, message components, replies, stickers, and native Polls",
                "Read channel message history (subject to Message Content privileged intent in guilds)",
                "Edit the bot's OWN messages; delete any message (with MANAGE_MESSAGES)",
                "Bulk-delete 2 to 100 messages under 14 days old (with optional filter_old)",
                "Crosspost Announcement messages, pin/unpin messages (requires PIN_MESSAGES), manage/list reactions, trigger typing, inspect poll voters, and end polls early"
            ],
            "threads_and_forums": [
                "Start threads from messages, start standalone threads, and create Forum/Media posts with tags",
                "List active guild threads and archived public/private threads",
                "Join/leave threads and add/remove/list thread members; archive/lock threads via modify_channel"
            ],
            "roles_and_members": [
                "Create, modify, reorder, and delete roles positioned strictly below the bot's highest role",
                "Inspect global users, open DM channels (with mutual guild & user privacy allowance)",
                "List/search/inspect guild members (requires Server Members privileged intent for full listing)",
                "Modify member nicknames, roles, voice mute/deafen/move/disconnect, and timeouts (up to 28 days)",
                "Kick, ban, unban, list bans, bulk-ban up to 200 users, and dry-run/execute inactive member prunes"
            ],
            "moderation_automation_and_events": [
                "Create, modify, list, and delete Auto Moderation rules (keyword, spam, preset, mention spam, member profile)",
                "Create, list, inspect, and delete Invites and Webhooks; execute Webhooks with custom identity",
                "Create, modify, list, delete Scheduled Events and list interested users",
                "Open, inspect, modify, and close live Stage Instances; manage Stage speaker suppression; list voice regions",
                "Manage guild Emojis, Stickers, and Soundboard Sounds; trigger soundboard playback in voice channels",
                "Register, edit, delete, and bulk-overwrite Global and Guild Application Commands (slash & context menu)"
            ],
            "gateway_realtime_events": [
                "Connect/disconnect/reconnect to the Discord Gateway v10 WebSocket with automatic heartbeating, Op 7 Reconnect + Op 6 Resume, Op 9 Invalid Session handling, and close-code recovery",
                "Subscribe to filtered real-time Dispatch events (MESSAGE_CREATE, MESSAGE_REACTION_ADD, GUILD_MEMBER_ADD, AUTO_MODERATION_ACTION_EXECUTION, VOICE_STATE_UPDATE, GATEWAY_RECONNECT, etc.) by event_type, guild_id, and/or channel_id",
                "Poll or long-poll (wait_timeout_secs up to 30s) incoming Gateway events in real time",
                "Update the bot's live status and activity (Op 3 Presence Update) and request offline guild member chunks (Op 8 Request Guild Members)"
            ],
            "interactions_receiving_and_responding": [
                "Respond to slash commands, buttons, select menus, autocomplete, modals, and activity launches via respond_to_interaction (POST /interactions/{id}/{token}/callback)",
                "Get, edit (with files & Components v2), or delete the original response (@original) via manage_interaction_response",
                "Create, get, edit, or delete public or ephemeral followup messages via manage_interaction_followup",
                "Enable automatic sub-second Gateway deferral via configure_interaction_auto_defer so AI agents never miss Discord's 3-second initial response deadline"
            ]
        },
        "what_a_bot_cannot_do": [
            "Cannot act as a human user account ('self-botting' violates Discord ToS) or join servers via invite links — a human with MANAGE_GUILD must authorize the bot via OAuth2.",
            "Cannot use Discord's internal guild message search endpoint (GET /guilds/{id}/messages/search is user-only). Paginate list_messages per channel instead.",
            "Cannot manage friend requests, relationships, or Group DMs.",
            "Cannot DM arbitrary users unless sharing a mutual guild, the user allows server DMs, and the user has not blocked the bot.",
            "Cannot create a guild (or create from template) if the bot is already in 10 or more guilds.",
            "Cannot delete a guild unless the bot is the owner of that guild.",
            "Cannot modify/delete roles positioned at or above the bot's own highest role, nor kick/ban/timeout/edit members with an equal or higher highest role (or the server owner).",
            "Cannot edit messages authored by other users (only its own messages).",
            "Cannot bulk-delete messages older than 14 days (must delete individually), or batches smaller than 2 or larger than 100.",
            "Cannot read other users' message text/embeds/attachments/components in guilds without the Message Content privileged intent enabled in the Developer Portal (unless mentioned or in DMs).",
            "Cannot list all guild members without the Server Members privileged intent enabled in the Developer Portal.",
            "Cannot modify Nitro Boosts, server billing, or set/change a guild's Vanity URL (read-only).",
            "Cannot force-add users to a guild without a user OAuth2 access_token carrying the guilds.join scope.",
            "Cannot configure Community-only features (Welcome Screen, Onboarding, Announcement/Forum/Media/Stage channels) unless the guild has the COMMUNITY feature enabled.",
            "Cannot stream or receive real-time voice audio over REST alone (requires WebSocket Gateway + UDP/WebRTC voice connection).",
            "Cannot bypass Discord rate limits (global 50 req/s, per-route buckets, and 10,000 invalid requests per 10 minutes Cloudflare IP ban)."
        ],
        "channel_types": {
            "0": "GUILD_TEXT",
            "1": "DM",
            "2": "GUILD_VOICE",
            "4": "GUILD_CATEGORY",
            "5": "GUILD_ANNOUNCEMENT (requires COMMUNITY)",
            "10": "ANNOUNCEMENT_THREAD",
            "11": "PUBLIC_THREAD",
            "12": "PRIVATE_THREAD",
            "13": "GUILD_STAGE_VOICE (requires COMMUNITY)",
            "15": "GUILD_FORUM (requires COMMUNITY)",
            "16": "GUILD_MEDIA (requires COMMUNITY)"
        },
        "important_recent_changes": [
            "As of January 12, 2026, pinning and unpinning messages requires the dedicated PIN_MESSAGES (1 << 51) permission; MANAGE_MESSAGES alone is no longer sufficient."
        ],
        "gateway_intents": ALL_INTENTS,
        "permissions": ALL_PERMISSIONS
    })
}
