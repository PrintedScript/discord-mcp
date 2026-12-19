# discord-mcp

A Rust **Model Context Protocol (MCP)** server for the **Discord Bot API v10** (REST + Gateway WebSocket), built with the official Rust MCP SDK (`rmcp`), `reqwest`, `tokio-tungstenite`, and `tokio`. It gives AI agents **123 strongly-typed, guarded tools** to set up, configure, moderate, automate, and interact with Discord servers in real time.

---

## Highlights

- **123 MCP Tools Across 15 Discord API v10 Domains**: Complete coverage of server setup, channels, permission overwrites, messaging, multipart file uploads, Components v1 & v2, native polls, threads/forums, roles, members, moderation, AutoMod, invites, webhooks (including webhook message CRUD), scheduled events, Stage instances, voice state signaling, guild & application-owned emojis, stickers, soundboard sounds, server templates, integrations, application metadata & Linked Roles metadata, slash/context-menu commands & permissions, Interactions, real-time Gateway subscriptions, and built-in Discord reference guides.
- **Real-Time Discord Gateway v10 WebSocket Engine**:
  - Automatic `GET /gateway/bot` discovery, jittered **Op 10 (`Hello`)** heartbeating with **Op 11 (`Heartbeat ACK`)** latency tracking & zombie-connection recovery.
  - Full **Op 7 (`Reconnect`)** → non-1000 close (`4000`) → **Op 6 (`Resume`)** on `resume_gateway_url`, **Op 9 (`Invalid Session`)**, and fatal vs. resumable close-code handling (`4000–4014`).
  - Filtered named event subscriptions (`event_types`, `guild_id`, `channel_id`) with bounded ring buffers and up to **30-second real-time long-polling** (`poll_gateway_events`).
  - **Op 3 (`Presence Update`)**, **Op 4 (`Update Voice State`)**, **Op 8 (`Request Guild Members`)**, and optional **automatic Interaction deferral** so AI agents never miss Discord's 3-second initial interaction callback window.
- **Multipart File Uploads Everywhere**: Attach up to 10 files via `file_path` (local disk), `content_base64`, or `content_text` (UTF-8) with optional `spoiler: true` (`SPOILER_` prefix), alt-text `description`, and `attachment://filename` embedding across `send_message`, `edit_message`, `execute_webhook`, `manage_webhook_message`, `start_thread_without_message`, `respond_to_interaction`, `manage_interaction_response`, and `manage_interaction_followup`.
- **Agent-Friendly Safety & Ergonomics**:
  - **Human-readable permission & intent inputs**: Pass comma-separated permission names (e.g. `"VIEW_CHANNEL,SEND_MESSAGES,PIN_MESSAGES"`) or decimal bitfields, and human-readable Gateway intent names (e.g. `["GUILDS", "GUILD_MESSAGES", "MESSAGE_CONTENT"]`).
  - **Automatic rate-limit handling**: Tracks `X-RateLimit-Bucket`, `X-RateLimit-Remaining`, `X-RateLimit-Reset-After`, and transparently backs off & retries `429 Too Many Requests`.
  - **Audit Log attribution**: Administrative mutating tools accept `audit_log_reason`, automatically percent-encoded into `X-Audit-Log-Reason`.
  - **Pre-flight guardrails & enriched error hints**: Validates Snowflakes locally, checks Discord's 14-day bulk-delete window with optional `filter_old: true`, and enriches Discord API error codes (`50001`, `50013`, `50007`, `50034`, `40009`, `20001`, `4014`, etc.) with actionable guidance.
  - **Pure `stdio` JSON-RPC framing**: All `tracing` logs are routed strictly to `stderr`.

---

## Architecture & Module Layout

```text
DiscordMCP/
├── Cargo.toml
├── README.md
├── .env                          # DISCORD_BOT_TOKEN (gitignored)
├── tests/
│   └── discord_mcp_tests.rs      # Unit, wiremock REST/multipart, mock WS Gateway, & stdio E2E tests
└── src/
    ├── main.rs                   # Env/.env bootstrap, stderr tracing, rmcp stdio transport
    ├── lib.rs                    # Library exports
    ├── client.rs                 # Discord REST v10 client, rate-limit tracker, multipart, snowflake helpers
    ├── gateway.rs                # Discord Gateway v10 WS state machine, Op 1/2/3/4/6/7/8/9/10/11, subscriptions, auto-defer
    ├── error.rs                  # Discord API error parser & actionable error-code diagnostics
    ├── permissions.rs            # Complete 53-bit Discord permissions table (0..=52, incl. PIN_MESSAGES)
    ├── capabilities.rs           # Structured Discord bot capabilities, limits, intents & permissions guide
    ├── server.rs                 # DiscordMcpServer composing all 15 domain ToolRouters + ServerHandler
    └── tools/
        ├── mod.rs                # Shared MCP response helpers & multipart file attachment builder
        ├── bot.rs                # 5 tools  — Bot identity, profile, guilds, leave, capabilities/permissions helper
        ├── guides.rs             # 4 tools  — Message formatting, signed CDN URLs/uploads, Components v1 & v2, Gateway events guide
        ├── guilds.rs             # 11 tools — Guild setup, settings, widget, vanity, welcome, onboarding, incidents, audit log
        ├── channels.rs           # 9 tools  — Channel CRUD, reordering, permission overwrites, follow announcements
        ├── messages.rs           # 14 tools — Messages, files, replies, bulk delete, crosspost, pins, reactions, typing, polls
        ├── threads.rs            # 6 tools  — Threads, Forum/Media posts, archived threads, thread membership
        ├── roles.rs              # 6 tools  — Role CRUD & hierarchy reordering
        ├── members.rs            # 14 tools — Users, DMs, members, nicknames, timeouts, voice mod, kick, ban, bulk-ban, prune
        ├── automod.rs            # 5 tools  — Auto Moderation rules CRUD
        ├── invites_webhooks.rs   # 10 tools — Invites CRUD, Webhooks CRUD, execute webhook & webhook message CRUD
        ├── events_voice.rs       # 7 tools  — Scheduled Events, Stage Instances, voice regions & Stage speaker state
        ├── expressions.rs        # 8 tools  — Guild Emojis, Application Emojis, Stickers, Soundboard Sounds
        ├── admin_apps.rs         # 8 tools  — Templates, Integrations, App Commands & perms, App & Linked Role metadata
        ├── gateway.rs            # 12 tools — Gateway connect/resume/status/quota, subscriptions, long-poll, presence, Op 4/8
        └── interactions.rs       # 4 tools  — Interaction callbacks, @original responses, followups, Gateway auto-defer
```

---

## Discord Developer Portal Setup

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications) and add a **Bot** user.
2. Copy the **Bot Token** into `.env` (or pass it via your MCP client's `env` block):
   ```env
   DISCORD_BOT_TOKEN=your_bot_token_here
   ```
3. Under **Bot → Privileged Gateway Intents**, toggle on what your workflows need:
   - **Server Members Intent** — required for `list_members`, `request_guild_members` (with empty query), and `GUILD_MEMBER_*` Gateway events.
   - **Message Content Intent** — required to read other users' message text, embeds, attachments, and components in guilds via `list_messages`/`get_message` or `MESSAGE_CREATE`.
   - **Presence Intent** — required only if subscribing to `PRESENCE_UPDATE` events.
4. Invite the bot via **OAuth2 → URL Generator** with scopes `bot` + `applications.commands` and the granular permissions your agent needs.
   - **Important (Jan 12, 2026 change):** Pinning and unpinning messages now requires the dedicated **`PIN_MESSAGES`** (`1 << 51`) permission; `MANAGE_MESSAGES` alone is no longer sufficient.
5. In your Discord server's **Roles** settings, place the bot's highest role **above** any roles or members you want the AI agent to manage.

---

## Build & MCP Client Configuration

```bash
cargo build --release
```

Compiled binary paths:
- Windows: `target/release/discord-mcp.exe`
- macOS / Linux: `target/release/discord-mcp`

### Environment Variables

| Variable | Required | Default | Description |
|---|---|---|---|
| `DISCORD_BOT_TOKEN` | Yes | — | Discord Bot token (automatically strips accidental `Bot ` prefix; falls back to `.env` in working directory) |
| `RUST_LOG` | No | `info` | `tracing` filter written strictly to `stderr` (e.g. `warn`, `discord_mcp=debug`) |
| `DISCORD_API_BASE` | No | `https://discord.com/api/v10` | Override REST API base URL (primarily for local/mock testing) |
| `DISCORD_GATEWAY_URL` | No | Discovered via `GET /gateway/bot` | Override WebSocket Gateway URL (primarily for local/mock testing) |

### Example MCP Host Configuration

```json
{
  "mcpServers": {
    "discord": {
      "command": "/path/to/DiscordMCP/target/release/discord-mcp",
      "env": {
        "DISCORD_BOT_TOKEN": "YOUR_DISCORD_BOT_TOKEN",
        "RUST_LOG": "warn"
      }
    }
  }
}
```

> On Windows, point `command` to `C:/path/to/DiscordMCP/target/release/discord-mcp.exe`.

---

## Agent Usage Examples

### 1. Uploading Files & Components v2 (`flags: 32768`)
```json
{
  "tool": "send_message",
  "arguments": {
    "channel_id": "123456789012345678",
    "flags": 32768,
    "files": [
      { "filename": "report.md", "content_text": "# Audit Report\nAll checks passed." }
    ],
    "components": [
      {
        "type": 17,
        "accent_color": 5793266,
        "components": [
          { "type": 10, "content": "## Server Audit Complete\nReview the attached report below." },
          { "type": 14, "divider": true, "spacing": 1 },
          { "type": 13, "file": { "url": "attachment://report.md" } }
        ]
      }
    ]
  }
}
```

### 2. Listening for Live Events & Handling Slash Commands Without Hitting the 3-Second Timeout
1. Call `configure_interaction_auto_defer` with `{ "enabled": true, "ephemeral": false }`.
2. Call `subscribe_gateway_events` with `{ "subscription_id": "cmd-watch", "event_types": ["INTERACTION_CREATE", "MESSAGE_CREATE"], "guild_id": "<GUILD_ID>" }` (auto-connects the Gateway with automatic heartbeating and Op 7 Reconnect / Op 6 Resume).
3. Call `poll_gateway_events` with `{ "subscription_id": "cmd-watch", "wait_timeout_secs": 20 }`.
4. When an `INTERACTION_CREATE` arrives (already auto-deferred with `_mcp_auto_deferred: true`), reply anytime within 15 minutes using `manage_interaction_response` (`action: "edit"`) or `manage_interaction_followup` (`action: "create"`).

---

## Complete Tool Reference (123 Tools)

### 1. Bot Identity & Capabilities (`src/tools/bot.rs` — 5 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `get_bot_info` | `GET /users/@me` + `GET /oauth2/applications/@me` | *(none)* | Returns bot user profile, OAuth2 application metadata, and a ready-to-use OAuth2 invite URL template. |
| `modify_bot_profile` | `PATCH /users/@me` | `username?`, `avatar?` (base64 data URI or `""` to clear), `banner?` | Subject to strict Discord username change rate limits. |
| `list_bot_guilds` | `GET /users/@me/guilds` | `before?`, `after?`, `limit?` (1–200), `with_counts?` | Lists all guilds the bot is a member of. |
| `leave_guild` | `DELETE /users/@me/guilds/{guild_id}` | `guild_id` | Permanently leaves a guild; bot must be re-invited by a server admin to return. |
| `get_discord_bot_capabilities` | *(local)* | `decode_bitfield?` (decimal string), `encode_permissions?` (`string[]`) | Returns the full Discord Bot API v10 capabilities/limitations guide, channel types, all 21 Gateway intents, and all 53-bit permission flags; optionally encodes/decodes permission bitfields. |

---

### 2. Reference Guides & Interactive Helpers (`src/tools/guides.rs` — 4 tools)

| Tool | Reference | Key Parameters | What It Provides |
|---|---|---|---|
| `get_message_formatting_guide` | [Message Formatting](https://docs.discord.com/developers/reference#message-formatting) | `unix_timestamp?`, `iso_timestamp?` | Complete syntax for user/channel/role/game/slash-command mentions, custom/animated emojis, all **9 timestamp styles** (`t`, `T`, `d`, `D`, `f`, `F`, `s`, `S`, `R`), **4 guild navigation links** (`<id:customize>`, `<id:browse>`, `<id:guide>`, `<id:linked-roles>`), and Discord Markdown. Supplying a timestamp generates ready-to-paste `<t:...:STYLE>` tags. |
| `get_attachment_and_cdn_guide` | [Signed CDN URLs](https://docs.discord.com/developers/reference#signed-attachment-cdn-urls) & [Uploading Files](https://docs.discord.com/developers/reference#uploading-files) | `inspect_cdn_url?` | Explains `ex`/`is`/`hm` CDN signatures (~24h expiry), refresh patterns, multipart upload limits (20 MiB baseline, max 10 files), and `attachment://` usage. Passing `inspect_cdn_url` decodes hex `ex`/`is` timestamps, checks expiry/remaining seconds, and returns the query-less base URL. |
| `get_components_guide` | [Components Overview](https://docs.discord.com/developers/components/overview) | `section?` (`"all"`, `"v1"`, `"v2"`, `"types"`, `"examples"`) | Full guide to Components v1 and Components v2 (`IS_COMPONENTS_V2 = 32768`), all component types (`1–17`: ActionRow, Button styles 1–6, Select Menus, TextInput, Section, TextDisplay, Thumbnail, MediaGallery, File, Separator, Container), limits (40 components, 4000 chars), and copy-paste JSON templates. |
| `get_gateway_events_guide` | [Gateway Events](https://docs.discord.com/developers/events/gateway-events) | `category?`, `intent?` (or `"NONE"`), `event_name?` | Exhaustive catalog of all Discord Gateway v10 Receive Events, Send Events (opcodes), required/privileged Gateway Intents, and `discord-mcp` synthetic lifecycle events, filterable by category, intent, or event name substring. |

---

### 3. Guilds & Server Setup (`src/tools/guilds.rs` — 11 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `get_guild` | `GET /guilds/{guild_id}` | `guild_id`, `with_counts?` (default `true`) | Full server metadata, features, roles, and approximate member/presence counts. |
| `get_guild_preview` | `GET /guilds/{guild_id}/preview` | `guild_id` | Public preview for discoverable servers (works even if the bot is not a member). |
| `create_guild` | `POST /guilds` | `name` (2–100 chars), `icon?`, `verification_level?`, `default_message_notifications?`, `explicit_content_filter?`, `roles?`, `channels?` | *Note:* Discord increasingly rejects bot calls to `POST /guilds` with `20001: Bots cannot use this endpoint`. |
| `modify_guild` | `PATCH /guilds/{guild_id}` | `guild_id`, `name?`, `description?`, `verification_level?` (0–4), `default_message_notifications?`, `explicit_content_filter?`, `afk_channel_id?`, `afk_timeout?`, `system_channel_id?`, `system_channel_flags?`, `rules_channel_id?`, `public_updates_channel_id?`, `safety_alerts_channel_id?`, `preferred_locale?`, `features?`, `icon?`, `banner?`, `audit_log_reason?` | Requires `MANAGE_GUILD`. Empty string on nullable channel IDs clears them. |
| `delete_guild` | `DELETE /guilds/{guild_id}` | `guild_id` | Permanently deletes a guild; succeeds **only** if the bot is the guild owner. |
| `manage_guild_widget` | `GET` / `PATCH /guilds/{guild_id}/widget` & `GET .../widget.json` | `guild_id`, `action` (`"get"`, `"get_data"`, `"modify"`), `enabled?`, `channel_id?`, `audit_log_reason?` | Requires `MANAGE_GUILD` for `get`/`modify`. |
| `get_guild_vanity_url` | `GET /guilds/{guild_id}/vanity-url` | `guild_id` | Read-only (bots cannot edit vanity URLs). Requires `MANAGE_GUILD` and a guild with `VANITY_URL` (Boost Level 3). |
| `manage_welcome_screen` | `GET` / `PATCH /guilds/{guild_id}/welcome-screen` | `guild_id`, `action` (`"get"`, `"modify"`), `enabled?`, `description?`, `welcome_channels?`, `audit_log_reason?` | Requires `COMMUNITY` guild feature (`MANAGE_GUILD` to modify). |
| `manage_guild_onboarding` | `GET` / `PUT /guilds/{guild_id}/onboarding` | `guild_id`, `action` (`"get"`, `"modify"`), `payload?` (prompts, `default_channel_ids`, `enabled`, `mode`), `audit_log_reason?` | Requires `COMMUNITY` feature; `MANAGE_GUILD` + `MANAGE_ROLES` to modify. |
| `modify_guild_incident_actions` | `PUT /guilds/{guild_id}/incident-actions` | `guild_id`, `invites_disabled_until?` (ISO8601 up to +24h, or `""` to clear), `dms_disabled_until?` | Pause/unpause invites and member DMs during raids. Requires `MANAGE_GUILD`. |
| `get_audit_log` | `GET /guilds/{guild_id}/audit-logs` | `guild_id`, `user_id?`, `action_type?`, `before?`, `after?`, `limit?` (1–100) | Inspect server administrative history. Requires `VIEW_AUDIT_LOG`. |

---

### 4. Channels & Permission Overwrites (`src/tools/channels.rs` — 9 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_guild_channels` | `GET /guilds/{guild_id}/channels` | `guild_id` | Returns all categories, text, voice, announcement, stage, forum, and media channels (excludes threads). |
| `get_channel` | `GET /channels/{channel_id}` | `channel_id` | Inspects any channel or thread. |
| `create_channel` | `POST /guilds/{guild_id}/channels` | `guild_id`, `name`, `channel_type?` (`0`=Text, `2`=Voice, `4`=Category, `5`=Announcement, `13`=Stage, `15`=Forum, `16`=Media), `topic?`, `parent_id?`, `position?`, `nsfw?`, `rate_limit_per_user?` (0–21600), `bitrate?`, `user_limit?`, `default_auto_archive_duration?`, `permission_overwrites?`, `available_tags?`, `audit_log_reason?` | Requires `MANAGE_CHANNELS`. Types `5`, `13`, `15`, `16` require `COMMUNITY`. |
| `modify_channel` | `PATCH /channels/{channel_id}` | `channel_id`, `name?`, `channel_type?` (0↔5), `topic?`, `position?`, `parent_id?` (`""` removes category), `nsfw?`, `rate_limit_per_user?`, `bitrate?`, `user_limit?`, `permission_overwrites?`, `default_auto_archive_duration?`, `archived?`, `locked?`, `invitable?`, `auto_archive_duration?`, `available_tags?`, `applied_tags?`, `audit_log_reason?` | Works for both channels (`MANAGE_CHANNELS`) and threads (`MANAGE_THREADS`). |
| `delete_channel` | `DELETE /channels/{channel_id}` | `channel_id`, `audit_log_reason?` | Permanently deletes a guild channel/thread or closes a DM. Cannot delete Community-required channels. |
| `modify_channel_positions` | `PATCH /guilds/{guild_id}/channels` | `guild_id`, `positions`: `[{ id, position?, lock_permissions?, parent_id? }]` | Batch reorders channels. `parent_id: ""` removes a channel from its category (at most 1 `parent_id` change per call per Discord API). Requires `MANAGE_CHANNELS`. |
| `edit_channel_permission` | `PUT /channels/{channel_id}/permissions/{overwrite_id}` | `channel_id`, `overwrite_id`, `target_type` (`0`=role, `1`=member), `allow?`, `deny?`, `audit_log_reason?` | `allow`/`deny` accept decimal bitfields **or** comma-separated permission names (e.g. `"VIEW_CHANNEL,SEND_MESSAGES"`). Requires `MANAGE_ROLES`. |
| `delete_channel_permission` | `DELETE /channels/{channel_id}/permissions/{overwrite_id}` | `channel_id`, `overwrite_id`, `audit_log_reason?` | Removes a role or member permission overwrite. Requires `MANAGE_ROLES`. |
| `follow_announcement_channel` | `POST /channels/{channel_id}/followers` | `channel_id` (Announcement channel), `webhook_channel_id` (target text channel), `audit_log_reason?` | Auto-crossposts published announcements into the target channel. Requires `MANAGE_WEBHOOKS` in target channel. |

---

### 5. Messages, Files, Reactions, Pins & Polls (`src/tools/messages.rs` — 14 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_messages` | `GET /channels/{channel_id}/messages` | `channel_id`, `limit?` (1–100), `before?`, `after?`, `around?` | Requires `VIEW_CHANNEL` + `READ_MESSAGE_HISTORY` (+ `Message Content` intent to read others' text in guilds). |
| `get_message` | `GET /channels/{channel_id}/messages/{message_id}` | `channel_id`, `message_id` | Fetches a single message (also used to refresh expired signed attachment CDN URLs). |
| `send_message` | `POST /channels/{channel_id}/messages` | `channel_id`, `content?`, `embeds?`, `components?`, `reply_to_message_id?`, `tts?`, `allowed_mentions?`, `sticker_ids?`, `poll?`, `flags?` (`4`, `4096`, `32768`), `files?` (up to 10) | Full JSON or `multipart/form-data` upload. Supports Components v1 & v2 (`flags: 32768`) and native Polls (`SEND_POLLS`). |
| `edit_message` | `PATCH /channels/{channel_id}/messages/{message_id}` | `channel_id`, `message_id`, `content?`, `embeds?`, `components?`, `allowed_mentions?`, `flags?`, `attachments?` (retain/clear), `files?` (append new) | Bots can **only** edit their own messages. `IS_COMPONENTS_V2` (`32768`) cannot be removed once set. |
| `delete_message` | `DELETE /channels/{channel_id}/messages/{message_id}` | `channel_id`, `message_id`, `audit_log_reason?` | Deleting other users' messages requires `MANAGE_MESSAGES`. Works on messages of any age. |
| `bulk_delete_messages` | `POST /channels/{channel_id}/messages/bulk-delete` | `channel_id`, `message_ids` (2–100), `filter_old?` (default `false`), `audit_log_reason?` | Validates 14-day Snowflake age locally; `filter_old: true` skips older messages cleanly, and a 1-message filtered result falls back to single delete. Requires `MANAGE_MESSAGES`. |
| `crosspost_message` | `POST /channels/{channel_id}/messages/{message_id}/crosspost` | `channel_id`, `message_id` | Publishes an Announcement channel message to all followers. |
| `list_pinned_messages` | `GET /channels/{channel_id}/pins` | `channel_id` | Lists up to 50 pinned messages in a channel. |
| `pin_or_unpin_message` | `PUT` / `DELETE /channels/{channel_id}/messages/pins/{message_id}` | `channel_id`, `message_id`, `action` (`"pin"`, `"unpin"`), `audit_log_reason?` | Requires dedicated **`PIN_MESSAGES`** (`1 << 51`) permission (split from `MANAGE_MESSAGES` on Jan 12, 2026). |
| `manage_reaction` | `PUT` / `DELETE /channels/{channel_id}/messages/{message_id}/reactions/...` | `channel_id`, `message_id`, `action` (`"add"`, `"remove_own"`, `"remove_user"`, `"clear_emoji"`, `"clear_all"`), `emoji?` (Unicode or `name:id`), `user_id?` | Automatically URL-encodes Unicode and `<:name:id>` / `<a:name:id>` emoji strings. `remove_user`/`clear_*` require `MANAGE_MESSAGES`. |
| `get_reactions` | `GET /channels/{channel_id}/messages/{message_id}/reactions/{emoji}` | `channel_id`, `message_id`, `emoji`, `after?`, `limit?` (1–100) | Lists users who reacted with the given emoji. |
| `trigger_typing` | `POST /channels/{channel_id}/typing` | `channel_id` | Displays the bot's typing indicator for ~10 seconds or until a message is sent. |
| `get_poll_answer_voters` | `GET /channels/{channel_id}/polls/{message_id}/answers/{answer_id}` | `channel_id`, `message_id`, `answer_id` (1-based), `after?`, `limit?` (1–100) | Lists users who voted for a specific native poll answer. |
| `end_poll` | `POST /channels/{channel_id}/polls/{message_id}/expire` | `channel_id`, `message_id` | Immediately finalizes/expires an active poll authored by the bot. |

---

### 6. Threads & Forums (`src/tools/threads.rs` — 6 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `start_thread_from_message` | `POST /channels/{channel_id}/messages/{message_id}/threads` | `channel_id`, `message_id`, `name`, `auto_archive_duration?` (60/1440/4320/10080), `rate_limit_per_user?`, `audit_log_reason?` | Starts a public/announcement thread anchored to an existing message. |
| `start_thread_without_message` | `POST /channels/{channel_id}/threads` | `channel_id`, `name`, `thread_type?` (`10`/`11`/`12`), `auto_archive_duration?`, `invitable?`, `rate_limit_per_user?`, `message?` (required for Forum/Media posts), `applied_tags?`, `files?` (multipart uploads for Forum/Media), `audit_log_reason?` | Creates either a standalone thread in a text channel or a tagged post with files in a Forum/Media channel. |
| `list_active_guild_threads` | `GET /guilds/{guild_id}/threads/active` | `guild_id` | Lists all active public and private threads across the guild. |
| `list_archived_threads` | `GET /channels/{channel_id}/threads/archived/{public\|private}` or `.../users/@me/threads/archived/private` | `channel_id`, `scope?` (`"public"`, `"private"`, `"joined_private"`), `before?`, `limit?` | Paginates archived threads (`private` requires `MANAGE_THREADS`). |
| `manage_thread_membership` | `PUT` / `DELETE /channels/{thread_id}/thread-members/{@me\|user_id}` | `thread_id`, `action` (`"join"`, `"leave"`, `"add_member"`, `"remove_member"`), `user_id?` | Adds or removes the bot or another member from a thread. |
| `list_thread_members` | `GET /channels/{thread_id}/thread-members` | `thread_id`, `with_member?`, `after?`, `limit?` (1–100) | Lists thread members (requires `GUILD_MEMBERS` privileged intent). |

---

### 7. Roles & Hierarchy (`src/tools/roles.rs` — 6 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_roles` | `GET /guilds/{guild_id}/roles` | `guild_id` | Lists all roles including `@everyone`, positions, and permission bitfields. |
| `get_role` | `GET /guilds/{guild_id}/roles/{role_id}` | `guild_id`, `role_id` | Fetches a single role object. |
| `create_role` | `POST /guilds/{guild_id}/roles` | `guild_id`, `name?`, `permissions?` (bitfield or comma-separated names), `color?` (RGB int), `hoist?`, `mentionable?`, `unicode_emoji?`, `icon?`, `audit_log_reason?` | Requires `MANAGE_ROLES` (max 250 roles per guild). |
| `modify_role` | `PATCH /guilds/{guild_id}/roles/{role_id}` | `guild_id`, `role_id`, `name?`, `permissions?`, `color?`, `hoist?`, `mentionable?`, `unicode_emoji?`, `icon?`, `audit_log_reason?` | Role must sit strictly below the bot's highest role. Requires `MANAGE_ROLES`. |
| `modify_role_positions` | `PATCH /guilds/{guild_id}/roles` | `guild_id`, `positions`: `[{ id, position? }]`, `audit_log_reason?` | Reorders role hierarchy below the bot's highest role. Requires `MANAGE_ROLES`. |
| `delete_role` | `DELETE /guilds/{guild_id}/roles/{role_id}` | `guild_id`, `role_id`, `audit_log_reason?` | Permanently deletes a role below the bot's highest role. Requires `MANAGE_ROLES`. |

---

### 8. Members, Moderation, Bans & DMs (`src/tools/members.rs` — 14 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `get_user` | `GET /users/{user_id}` | `user_id` | Fetches a global Discord user object. |
| `create_dm_channel` | `POST /users/@me/channels` | `user_id` | Opens/retrieves a DM channel ID for `send_message`. User must share a mutual guild and allow server DMs. |
| `list_members` | `GET /guilds/{guild_id}/members` | `guild_id`, `limit?` (1–1000), `after?` | Requires `GUILD_MEMBERS` privileged intent. |
| `search_members` | `GET /guilds/{guild_id}/members/search` | `guild_id`, `query` (username/nick prefix), `limit?` (1–1000) | Prefix search across guild members. |
| `get_member` | `GET /guilds/{guild_id}/members/{user_id}` | `guild_id`, `user_id` | Inspects a member's roles, join date, nick, and timeout state. |
| `modify_member` | `PATCH /guilds/{guild_id}/members/{user_id}` | `guild_id`, `user_id`, `nick?`, `roles?`, `mute?`, `deaf?`, `channel_id?` (`""` disconnects from voice), `communication_disabled_until?` (ISO8601 up to 28 days, `""` clears timeout), `flags?`, `audit_log_reason?` | Target must sit strictly below the bot's highest role. Requires corresponding permission (`MANAGE_NICKNAMES`, `MANAGE_ROLES`, `MUTE_MEMBERS`, `DEAFEN_MEMBERS`, `MOVE_MEMBERS`, `MODERATE_MEMBERS`). |
| `modify_bot_nickname` | `PATCH /guilds/{guild_id}/members/@me` | `guild_id`, `nick?` (`""` clears), `bio?`, `audit_log_reason?` | Changes the bot's own nickname/bio in the guild (`CHANGE_NICKNAME`). |
| `manage_member_role` | `PUT` / `DELETE /guilds/{guild_id}/members/{user_id}/roles/{role_id}` | `guild_id`, `user_id`, `role_id`, `action` (`"add"`, `"remove"`), `audit_log_reason?` | Adds or removes a single role without overwriting other roles (`MANAGE_ROLES`). |
| `kick_member` | `DELETE /guilds/{guild_id}/members/{user_id}` | `guild_id`, `user_id`, `audit_log_reason?` | Kicks a member below the bot's highest role (`KICK_MEMBERS`). |
| `list_bans` | `GET /guilds/{guild_id}/bans[/{user_id}]` | `guild_id`, `user_id?`, `limit?` (1–1000), `before?`, `after?` | Lists guild bans or looks up a single user's ban (`BAN_MEMBERS`). |
| `ban_member` | `PUT /guilds/{guild_id}/bans/{user_id}` | `guild_id`, `user_id`, `delete_message_seconds?` (0–604800), `audit_log_reason?` | Bans a user and optionally deletes up to 7 days of messages (`BAN_MEMBERS`). |
| `unban_member` | `DELETE /guilds/{guild_id}/bans/{user_id}` | `guild_id`, `user_id`, `audit_log_reason?` | Removes an existing ban (`BAN_MEMBERS`). |
| `bulk_ban_members` | `POST /guilds/{guild_id}/bulk-ban` | `guild_id`, `user_ids` (1–200), `delete_message_seconds?` (0–604800), `audit_log_reason?` | Anti-raid batch ban of up to 200 users (`BAN_MEMBERS` + `MANAGE_GUILD`). |
| `prune_members` | `GET` / `POST /guilds/{guild_id}/prune` | `guild_id`, `mode` (`"preview"`, `"execute"`), `days?` (1–30), `include_roles?`, `compute_prune_count?`, `audit_log_reason?` | Dry-run count (`preview`) or kick inactive members (`execute`). Requires `MANAGE_GUILD` + `KICK_MEMBERS`. |

---

### 9. Auto Moderation (`src/tools/automod.rs` — 5 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_automod_rules` | `GET /guilds/{guild_id}/auto-moderation/rules` | `guild_id` | Lists all guild AutoMod rules (`MANAGE_GUILD`). |
| `get_automod_rule` | `GET /guilds/{guild_id}/auto-moderation/rules/{rule_id}` | `guild_id`, `rule_id` | Inspects a single AutoMod rule (`MANAGE_GUILD`). |
| `create_automod_rule` | `POST /guilds/{guild_id}/auto-moderation/rules` | `guild_id`, `name`, `event_type` (`1`=MESSAGE_SEND, `2`=MEMBER_UPDATE), `trigger_type` (`1`=KEYWORD, `3`=SPAM, `4`=KEYWORD_PRESET, `5`=MENTION_SPAM, `6`=MEMBER_PROFILE), `trigger_metadata?`, `actions` (`1`=BLOCK, `2`=ALERT, `3`=TIMEOUT, `4`=BLOCK_INTERACTION), `enabled?`, `exempt_roles?` (max 20), `exempt_channels?` (max 50), `audit_log_reason?` | Requires `MANAGE_GUILD`. |
| `modify_automod_rule` | `PATCH /guilds/{guild_id}/auto-moderation/rules/{rule_id}` | `guild_id`, `rule_id`, `name?`, `event_type?`, `trigger_metadata?`, `actions?`, `enabled?`, `exempt_roles?`, `exempt_channels?`, `audit_log_reason?` | Requires `MANAGE_GUILD`. |
| `delete_automod_rule` | `DELETE /guilds/{guild_id}/auto-moderation/rules/{rule_id}` | `guild_id`, `rule_id`, `audit_log_reason?` | Requires `MANAGE_GUILD`. |

---

### 10. Invites & Webhooks (`src/tools/invites_webhooks.rs` — 10 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_invites` | `GET /guilds/{guild_id}/invites` or `GET /channels/{channel_id}/invites` | `guild_id?` XOR `channel_id?` | Requires `MANAGE_GUILD` (guild scope) or `MANAGE_CHANNELS` (channel scope). |
| `get_invite` | `GET /invites/{invite_code}` | `invite_code`, `with_counts?`, `with_expiration?`, `guild_scheduled_event_id?` | Inspects an invite code's target guild, channel, counts, and expiry. |
| `create_invite` | `POST /channels/{channel_id}/invites` | `channel_id`, `max_age?` (0–604800s), `max_uses?` (0–100), `temporary?`, `unique?`, `target_type?`, `target_user_id?`, `target_application_id?`, `audit_log_reason?` | Requires `CREATE_INSTANT_INVITE`. |
| `delete_invite` | `DELETE /invites/{invite_code}` | `invite_code`, `audit_log_reason?` | Revokes an invite (`MANAGE_CHANNELS` or `MANAGE_GUILD`). |
| `list_webhooks` | `GET /guilds/{guild_id}/webhooks` or `GET /channels/{channel_id}/webhooks` | `guild_id?` XOR `channel_id?` | Requires `MANAGE_WEBHOOKS`. |
| `create_webhook` | `POST /channels/{channel_id}/webhooks` | `channel_id`, `name` (1–80 chars), `avatar?` (base64 data URI), `audit_log_reason?` | Max 15 webhooks per channel (`MANAGE_WEBHOOKS`). |
| `modify_webhook` | `PATCH /webhooks/{webhook_id}` | `webhook_id`, `name?`, `avatar?`, `channel_id?`, `audit_log_reason?` | Requires `MANAGE_WEBHOOKS`. |
| `delete_webhook` | `DELETE /webhooks/{webhook_id}` | `webhook_id`, `audit_log_reason?` | Permanently deletes a webhook (`MANAGE_WEBHOOKS`). |
| `execute_webhook` | `POST /webhooks/{webhook_id}/{webhook_token}` | `webhook_id`, `webhook_token`, `content?`, `username?`, `avatar_url?`, `embeds?`, `components?`, `thread_id?`, `thread_name?` (Forum post), `wait?` (default `true`), `allowed_mentions?`, `flags?` (incl. `32768`), `files?` (up to 10) | Authenticated via `webhook_token` (does not leak Bot token). Supports multipart file uploads. |
| `manage_webhook_message` | `GET` / `PATCH` / `DELETE /webhooks/{webhook_id}/{webhook_token}/messages/{message_id}` | `action` (`"get"`, `"edit"`, `"delete"`), `webhook_id`, `webhook_token`, `message_id`, `thread_id?`, `content?`, `embeds?`, `components?`, `flags?`, `allowed_mentions?`, `poll?`, `attachments?`, `files?` | Read, update (with multipart files/Components v2), or delete previously sent webhook messages. |

---

### 11. Scheduled Events, Stage Instances & Voice (`src/tools/events_voice.rs` — 7 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_scheduled_events` | `GET /guilds/{guild_id}/scheduled-events` | `guild_id`, `with_user_count?` (default `true`) | Lists scheduled events in a guild. |
| `create_scheduled_event` | `POST /guilds/{guild_id}/scheduled-events` | `guild_id`, `name`, `entity_type` (`1`=Stage, `2`=Voice, `3`=External), `scheduled_start_time` (ISO8601), `scheduled_end_time?` (required for External), `description?`, `channel_id?` (required for Stage/Voice), `location?` (required for External), `privacy_level?` (`2`), `image?`, `audit_log_reason?` | Requires `CREATE_EVENTS` or `MANAGE_EVENTS`. |
| `modify_scheduled_event` | `PATCH /guilds/{guild_id}/scheduled-events/{event_id}` | `guild_id`, `event_id`, `name?`, `description?`, `entity_type?`, `scheduled_start_time?`, `scheduled_end_time?`, `channel_id?`, `location?`, `status?` (`1`=Scheduled, `2`=Active, `3`=Completed, `4`=Canceled), `image?`, `audit_log_reason?` | Can start, complete, or cancel events (`MANAGE_EVENTS`). |
| `delete_scheduled_event` | `DELETE /guilds/{guild_id}/scheduled-events/{event_id}` | `guild_id`, `event_id` | Deletes a scheduled event (`MANAGE_EVENTS`). |
| `list_scheduled_event_users` | `GET /guilds/{guild_id}/scheduled-events/{event_id}/users` | `guild_id`, `event_id`, `limit?` (1–100), `with_member?`, `before?`, `after?` | Lists users subscribed to an event. |
| `manage_stage_instance` | `GET` / `POST` / `PATCH` / `DELETE /stage-instances[/{channel_id}]` | `action` (`"get"`, `"create"`, `"modify"`, `"delete"`), `channel_id`, `topic?` (1–120 chars), `privacy_level?`, `send_start_notification?` (`MENTION_EVERYONE`), `guild_scheduled_event_id?`, `audit_log_reason?` | Requires Stage Moderator permissions (`MANAGE_CHANNELS` + `MUTE_MEMBERS` + `MOVE_MEMBERS`) to create/modify/delete. |
| `manage_voice` | `GET /guilds/{guild_id}/regions` & `GET` / `PATCH /guilds/{guild_id}/voice-states/{user_id}` | `guild_id`, `action` (`"list_regions"`, `"get_user_voice_state"`, `"modify_user_voice_state"`), `user_id?` (or `"@me"`), `channel_id?`, `suppress?`, `request_to_speak_timestamp?` (`@me` in Stage) | Inspects voice regions and manages Stage speaker suppression / speak requests. |

---

### 12. Guild & Application Expressions (`src/tools/expressions.rs` — 8 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_guild_emojis` | `GET /guilds/{guild_id}/emojis` | `guild_id` | Lists custom emojis in a guild. |
| `manage_guild_emoji` | `POST` / `PATCH` / `DELETE /guilds/{guild_id}/emojis[/{emoji_id}]` | `guild_id`, `action` (`"create"`, `"modify"`, `"delete"`), `emoji_id?`, `name?`, `image?` (base64 data URI, max 256 KiB), `roles?`, `audit_log_reason?` | Requires `CREATE_GUILD_EXPRESSIONS` / `MANAGE_GUILD_EXPRESSIONS`. |
| `list_application_emojis` | `GET /applications/{app_id}/emojis` | `application_id?` (auto-resolved if omitted) | Lists all app-owned emojis (up to 2,000, usable in every server). |
| `manage_application_emoji` | `GET` / `POST` / `PATCH` / `DELETE /applications/{app_id}/emojis[/{emoji_id}]` | `action` (`"get"`, `"create"`, `"modify"`, `"delete"`), `application_id?`, `emoji_id?`, `name?` (unique), `image?` (PNG/JPEG/GIF/WebP/AVIF data URI, max 256 KiB) | Managed directly by the bot token without consuming guild emoji slots. |
| `list_guild_stickers` | `GET /guilds/{guild_id}/stickers` | `guild_id` | Lists custom stickers in a guild. |
| `manage_guild_sticker` | `GET` / `POST` (multipart) / `PATCH` / `DELETE /guilds/{guild_id}/stickers[/{sticker_id}]` | `guild_id`, `action` (`"get"`, `"create"`, `"modify"`, `"delete"`), `sticker_id?`, `name?` (2–30 chars), `description?`, `tags?`, `file_base64?` (PNG/APNG/GIF, max 512 KiB, 320×320), `file_mime?`, `audit_log_reason?` | Uploads stickers via `multipart/form-data`. Requires `CREATE_GUILD_EXPRESSIONS` / `MANAGE_GUILD_EXPRESSIONS`. |
| `list_soundboard_sounds` | `GET /guilds/{guild_id}/soundboard-sounds` or `GET /soundboard-default-sounds` | `guild_id?` (omit for Discord default sounds) | Lists custom guild soundboard sounds or built-in defaults. |
| `manage_soundboard_sound` | `POST`/`PATCH`/`DELETE /guilds/{guild_id}/soundboard-sounds[/{sound_id}]` & `POST /channels/{channel_id}/send-soundboard-sound` | `action` (`"create"`, `"modify"`, `"delete"`, `"send"`), `guild_id?`, `sound_id?`, `channel_id?`, `source_guild_id?`, `name?`, `sound?` (base64 MP3/OGG data URI, max 512 KiB / 5.2s), `volume?` (0.0–1.0), `emoji_id?`, `emoji_name?`, `audit_log_reason?` | Manages soundboard sounds (`CREATE_`/`MANAGE_GUILD_EXPRESSIONS`) and triggers sound playback in voice channels (`USE_SOUNDBOARD`). |

---

### 13. Templates, Integrations, App Metadata & Commands (`src/tools/admin_apps.rs` — 8 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `list_guild_templates` | `GET /guilds/{guild_id}/templates` or `GET /guilds/templates/{template_code}` | `guild_id?` XOR `template_code?` | Lists guild templates (`MANAGE_GUILD`) or inspects a public template snapshot by code. |
| `manage_guild_template` | `POST` / `PUT` / `PATCH` / `DELETE /guilds/{guild_id}/templates[/{code}]` & `POST /guilds/templates/{code}` | `action` (`"create"`, `"sync"`, `"modify"`, `"delete"`, `"create_guild_from_template"`), `guild_id?`, `template_code?`, `name?`, `description?`, `icon?` | Manages guild templates (`MANAGE_GUILD`). |
| `manage_guild_integrations` | `GET` / `DELETE /guilds/{guild_id}/integrations[/{integration_id}]` | `guild_id`, `action` (`"list"`, `"delete"`), `integration_id?`, `audit_log_reason?` | Requires `MANAGE_GUILD`. |
| `list_application_commands` | `GET /applications/{app_id}[/guilds/{guild_id}]/commands` | `application_id?`, `guild_id?` (omit for global), `with_localizations?` | Lists registered slash commands and context-menu commands. |
| `manage_application_command` | `POST` / `PATCH` / `DELETE` / `PUT /applications/{app_id}[/guilds/{guild_id}]/commands[/{command_id}]` | `action` (`"create"`, `"edit"`, `"delete"`, `"bulk_overwrite"`), `application_id?`, `guild_id?`, `command_id?`, `payload?` (object or array for `bulk_overwrite`) | Guild commands update instantly; global commands propagate within ~1 hour. |
| `get_application_command_permissions` | `GET /applications/{app_id}/guilds/{guild_id}/commands[/{command_id}]/permissions` | `guild_id`, `application_id?`, `command_id?` | Read-only with bot token (editing command permissions requires a user OAuth2 Bearer token). |
| `manage_application_metadata` | `GET` / `PATCH /applications/@me` | `action` (`"get"`, `"modify"`), `description?`, `custom_install_url?`, `role_connections_verification_url?`, `install_params?`, `integration_types_config?`, `flags?`, `icon?`, `cover_image?`, `interactions_endpoint_url?`, `tags?` (max 5), `event_webhooks_url?`, `event_webhooks_status?`, `event_webhooks_types?` | Inspects or edits the bot's own Discord Application metadata. |
| `manage_role_connection_metadata` | `GET` / `PUT /applications/{app_id}/role-connections/metadata` | `action` (`"get"`, `"update"`), `application_id?`, `records?` (0–5 objects with `type: 1..=8`, `key`, `name`, `description`) | Manages Linked Roles metadata schemas for the application. |

---

### 14. Real-Time Discord Gateway v10 (`src/tools/gateway.rs` — 12 tools)

| Tool | Endpoint / Opcode | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `get_gateway_bot_info` | `GET /gateway/bot` | *(none)* | Returns WebSocket URL, recommended `shards`, and `session_start_limit` (`total`, `remaining`, `reset_after`, `max_concurrency`). |
| `connect_gateway` | `wss://.../?v=10&encoding=json` (Op 10 → Op 2 `Identify` → `READY`) | `intents?` (names like `["GUILDS", "GUILD_MESSAGES", "MESSAGE_CONTENT"]`, `"ALL_NON_PRIVILEGED"`, or `"ALL"`), `presence?`, `wait_ready_secs?` (1–30) | Defaults to all non-privileged intents so bots without privileged intents don't get `4014`. Automatically heartbeats, detects zombie connections, and handles Op 7 Reconnect / Op 6 Resume / Op 9 Invalid Session. |
| `disconnect_gateway` | Close `1000` | *(none)* | Cleanly disconnects the active Gateway session and terminates the background loop. |
| `reconnect_gateway` | Close `4000` → Op 6 `Resume` (or `1000` → Op 2 `Identify`) | `fresh_session?` (default `false`), `wait_secs?` (1–20) | Triggers an Op 7-style Reconnect + Op 6 Resume on `resume_gateway_url` (or starts a fresh session if `fresh_session: true`). |
| `get_gateway_status` | *(local)* | *(none)* | Returns connection state, `session_id`, `resume_gateway_url`, `last_sequence`, `heartbeat_interval_ms`, `last_heartbeat_latency_ms`, `reconnect_count`, `resume_count`, active intents, auto-defer config, and subscriptions. |
| `subscribe_gateway_events` | *(local + optional auto-connect)* | `subscription_id?`, `event_types?` (e.g. `["MESSAGE_CREATE", "INTERACTION_CREATE", "GATEWAY_RECONNECT"]`), `guild_id?`, `channel_id?`, `max_buffer_size?` (1–2000), `auto_connect?` (default `true`), `connect_intents?`, `include_message_content_intent?` | Creates/updates a named filtered event queue. Auto-infers required intents and connects the Gateway if currently disconnected. |
| `unsubscribe_gateway_events` | *(local)* | `subscription_id` (or `"*"` for all) | Removes one or all active event subscriptions. |
| `list_gateway_subscriptions` | *(local)* | *(none)* | Lists every subscription's filters, buffered event count, and dropped count. |
| `poll_gateway_events` | *(local / async `Notify`)* | `subscription_id?` (omit for global buffer), `after_event_id?`, `limit?` (1–200), `consume?`, `wait_timeout_secs?` (0–30 long-poll) | Drains or peeks events. When `wait_timeout_secs > 0` and empty, waits in real time until at least one matching event arrives or the timeout elapses. |
| `update_bot_presence` | Gateway **Op 3** (`Presence Update`) | `status` (`"online"`, `"dnd"`, `"idle"`, `"invisible"`), `activity_name?`, `activity_type?` (`0`=Playing, `1`=Streaming, `2`=Listening, `3`=Watching, `4`=Custom, `5`=Competing), `activity_url?`, `afk?` | Updates the bot's live status and activity. Requires an active Gateway connection. |
| `update_voice_state` | Gateway **Op 4** (`Update Voice State`) | `guild_id`, `channel_id?` (omit or `""` to disconnect), `self_mute?`, `self_deaf?` | Joins, moves between, or leaves voice/stage channels (signaling only; triggers `VOICE_STATE_UPDATE` / `VOICE_SERVER_UPDATE`, does not stream audio). |
| `request_guild_members` | Gateway **Op 8** (`Request Guild Members`) | `guild_id`, `query?`, `limit?`, `user_ids?` (1–100), `presences?`, `nonce?` | Requests offline/filtered guild members; results arrive asynchronously as `GUILD_MEMBERS_CHUNK` Gateway events. |

---

### 15. Interactions: Callbacks, `@original`, Followups & Auto-Defer (`src/tools/interactions.rs` — 4 tools)

| Tool | Discord Endpoint | Key Parameters | Permissions / Notes |
|---|---|---|---|
| `respond_to_interaction` | `POST /interactions/{interaction_id}/{interaction_token}/callback` | `interaction_id`, `interaction_token`, `callback_type` (`1`=PONG, `4`=Reply, `5`=Defer Reply, `6`=Defer Component Update, `7`=Update Message, `8`=Autocomplete, `9`=Modal, `10`=Premium Required, `12`=Launch Activity), `with_response?`, `data?`, `content?`, `embeds?`, `components?`, `flags?` (`64`=Ephemeral, `32768`=Components v2), `allowed_mentions?`, `tts?`, `poll?`, `choices?`, `modal_custom_id?`, `modal_title?`, `files?` | Initial callback **must** be sent within 3 seconds of `INTERACTION_CREATE`. Supports multipart file uploads (`data.attachments`). |
| `manage_interaction_response` | `GET` / `PATCH` / `DELETE /webhooks/{app_id}/{interaction_token}/messages/@original` | `action` (`"get"`, `"edit"`, `"delete"`), `interaction_token`, `application_id?`, `thread_id?`, `content?`, `embeds?`, `components?`, `flags?`, `allowed_mentions?`, `poll?`, `attachments?`, `files?` | Fulfills a deferred response or updates/deletes the original reply within the 15-minute token window. |
| `manage_interaction_followup` | `POST` / `GET` / `PATCH` / `DELETE /webhooks/{app_id}/{interaction_token}[/messages/{message_id}]` | `action` (`"create"`, `"get"`, `"edit"`, `"delete"`), `interaction_token`, `application_id?`, `message_id?`, `thread_id?`, `wait?`, `content?`, `embeds?`, `components?`, `flags?` (`64`, `32768`), `allowed_mentions?`, `tts?`, `poll?`, `attachments?`, `files?` | Sends, reads, edits, or deletes public or ephemeral followup messages within 15 minutes. |
| `configure_interaction_auto_defer` | *(Gateway hook → `POST .../callback`)* | `enabled?`, `ephemeral?`, `component_mode?` (`"update"`=type 6, `"reply"`=type 5), `skip_command_names?`, `skip_custom_id_prefixes?` | Automatically acknowledges incoming Gateway `INTERACTION_CREATE` events within milliseconds (annotating them with `_mcp_auto_deferred: true`) so AI agents have 15 minutes to reply. Skips autocomplete (type 4) and any excluded commands/custom IDs that need to open a Modal immediately. |

---

## Discord Gateway v10 Events Guide

Use `get_gateway_events_guide` at runtime (or pass any event name below to `subscribe_gateway_events`). Events marked **Privileged** require toggling the corresponding intent in the Discord Developer Portal or Discord closes the socket with `4014`.

### Receive Events (Discord → Client)

| Category | Required Intent(s) | Events |
|---|---|---|
| **Protocol & Lifecycle** | *None (always sent)* | `HELLO` (Op 10), `HEARTBEAT` (Op 1), `HEARTBEAT_ACK` (Op 11), `RECONNECT` (Op 7), `INVALID_SESSION` (Op 9), `READY`, `RESUMED`, `USER_UPDATE` |
| **Guilds & Roles** | `GUILDS` (`1 << 0`) | `GUILD_CREATE`, `GUILD_UPDATE`, `GUILD_DELETE`, `GUILD_ROLE_CREATE`, `GUILD_ROLE_UPDATE`, `GUILD_ROLE_DELETE` |
| **Channels & Threads** | `GUILDS` (`1 << 0`) *(+ `DIRECT_MESSAGES` for DM pins; + `GUILD_MEMBERS` for full `THREAD_MEMBERS_UPDATE`)* | `CHANNEL_CREATE`, `CHANNEL_UPDATE`, `CHANNEL_DELETE`, `CHANNEL_PINS_UPDATE`, `THREAD_CREATE`, `THREAD_UPDATE`, `THREAD_DELETE`, `THREAD_LIST_SYNC`, `THREAD_MEMBER_UPDATE`, `THREAD_MEMBERS_UPDATE` |
| **Messages** | `GUILD_MESSAGES` (`1 << 9`), `DIRECT_MESSAGES` (`1 << 12`) *(+ **Privileged** `MESSAGE_CONTENT` `1 << 15` to read others' text/embeds/attachments/components in guilds)* | `MESSAGE_CREATE`, `MESSAGE_UPDATE`, `MESSAGE_DELETE`, `MESSAGE_DELETE_BULK` |
| **Reactions** | `GUILD_MESSAGE_REACTIONS` (`1 << 10`), `DIRECT_MESSAGE_REACTIONS` (`1 << 13`) | `MESSAGE_REACTION_ADD`, `MESSAGE_REACTION_REMOVE`, `MESSAGE_REACTION_REMOVE_ALL`, `MESSAGE_REACTION_REMOVE_EMOJI` |
| **Typing** | `GUILD_MESSAGE_TYPING` (`1 << 11`), `DIRECT_MESSAGE_TYPING` (`1 << 14`) | `TYPING_START` |
| **Polls** | `GUILD_MESSAGE_POLLS` (`1 << 24`), `DIRECT_MESSAGE_POLLS` (`1 << 25`) | `MESSAGE_POLL_VOTE_ADD`, `MESSAGE_POLL_VOTE_REMOVE` |
| **Members** | **Privileged** `GUILD_MEMBERS` (`1 << 1`) | `GUILD_MEMBER_ADD`, `GUILD_MEMBER_UPDATE`, `GUILD_MEMBER_REMOVE`, `GUILD_MEMBERS_CHUNK` |
| **Presences** | **Privileged** `GUILD_PRESENCES` (`1 << 8`) | `PRESENCE_UPDATE` |
| **Moderation** | `GUILD_MODERATION` (`1 << 2`) | `GUILD_AUDIT_LOG_ENTRY_CREATE` *(also needs `VIEW_AUDIT_LOG`)*, `GUILD_BAN_ADD`, `GUILD_BAN_REMOVE` |
| **Auto Moderation** | `AUTO_MODERATION_CONFIGURATION` (`1 << 20`), `AUTO_MODERATION_EXECUTION` (`1 << 21`) | `AUTO_MODERATION_RULE_CREATE`, `AUTO_MODERATION_RULE_UPDATE`, `AUTO_MODERATION_RULE_DELETE`, `AUTO_MODERATION_ACTION_EXECUTION` *(also needs `MANAGE_GUILD`)* |
| **Voice & Stage** | `GUILD_VOICE_STATES` (`1 << 7`), `GUILDS` (`1 << 0`), *None for `VOICE_SERVER_UPDATE`* | `VOICE_STATE_UPDATE`, `VOICE_SERVER_UPDATE`, `VOICE_CHANNEL_EFFECT_SEND`, `STAGE_INSTANCE_CREATE`, `STAGE_INSTANCE_UPDATE`, `STAGE_INSTANCE_DELETE` |
| **Expressions & Soundboard** | `GUILD_EXPRESSIONS` (`1 << 3`), *None for `SOUNDBOARD_SOUNDS`* | `GUILD_EMOJIS_UPDATE`, `GUILD_STICKERS_UPDATE`, `GUILD_SOUNDBOARD_SOUND_CREATE`, `GUILD_SOUNDBOARD_SOUND_UPDATE`, `GUILD_SOUNDBOARD_SOUND_DELETE`, `GUILD_SOUNDBOARD_SOUNDS_UPDATE`, `SOUNDBOARD_SOUNDS` |
| **Scheduled Events** | `GUILD_SCHEDULED_EVENTS` (`1 << 16`) | `GUILD_SCHEDULED_EVENT_CREATE`, `GUILD_SCHEDULED_EVENT_UPDATE`, `GUILD_SCHEDULED_EVENT_DELETE`, `GUILD_SCHEDULED_EVENT_USER_ADD`, `GUILD_SCHEDULED_EVENT_USER_REMOVE` |
| **Invites, Webhooks & Integrations** | `GUILD_INVITES` (`1 << 6`), `GUILD_WEBHOOKS` (`1 << 5`), `GUILD_INTEGRATIONS` (`1 << 4`) | `INVITE_CREATE`, `INVITE_DELETE`, `WEBHOOKS_UPDATE`, `GUILD_INTEGRATIONS_UPDATE`, `INTEGRATION_CREATE`, `INTEGRATION_UPDATE`, `INTEGRATION_DELETE` |
| **Interactions, Commands & Monetization** | *None (always sent)* | `INTERACTION_CREATE`, `APPLICATION_COMMAND_PERMISSIONS_UPDATE`, `ENTITLEMENT_CREATE`, `ENTITLEMENT_UPDATE`, `ENTITLEMENT_DELETE`, `SUBSCRIPTION_CREATE`, `SUBSCRIPTION_UPDATE`, `SUBSCRIPTION_DELETE` |
| **`discord-mcp` Synthetic Lifecycle** | *None (emitted locally)* | `GATEWAY_RECONNECT` (Op 7 / zombie / `reconnect_gateway`), `GATEWAY_INVALID_SESSION` (Op 9), `GATEWAY_DISCONNECTED` (WS close frame) |

### Send Events (Client → Discord)

| Opcode | Name | Handled By |
|---:|---|---|
| **1** | `Heartbeat` | Automatic in `GatewayManager` (with jitter & zombie ACK detection) |
| **2** | `Identify` | `connect_gateway` / `subscribe_gateway_events` (auto-connect) |
| **3** | `Update Presence` | `update_bot_presence` |
| **4** | `Update Voice State` | `update_voice_state` |
| **6** | `Resume` | Automatic on Op 7 / resumable disconnect & `reconnect_gateway` |
| **8** | `Request Guild Members` | `request_guild_members` |
| **31** | `Request Soundboard Sounds` | Discord Op 31 (use REST `list_soundboard_sounds` for direct lookup) |

---

## What a Discord Bot Cannot Do

Per the official Discord Developer Documentation and Terms of Service, bots cannot perform these actions (and `discord-mcp` documents these boundaries directly in its server instructions, capability guide, and error hints):

- **No self-botting or joining servers via invite links**: A human with `MANAGE_GUILD` must authorize the bot via OAuth2.
- **No native guild message search**: `GET /guilds/{id}/messages/search` is restricted to user clients; paginate `list_messages` per channel instead.
- **No friend requests, relationships, or Group DMs**: Direct messages require a mutual guild, user privacy allowance, and no block.
- **No editing other users' messages**: Only the bot's own messages can be edited; bulk-delete is limited to 2–100 messages under 14 days old.
- **Strict role hierarchy**: Bots cannot modify/delete roles or moderate members positioned at or above the bot's own highest role (or the server owner).
- **No modifying Nitro Boosts, billing, or Vanity URLs**: Vanity URLs are read-only (`get_guild_vanity_url`).
- **No user-OAuth2-only operations with a bot token**: Force-adding users to guilds (`guilds.join`), editing guild application command permissions (`applications.commands.permissions.update`), or reading private user connections require a user OAuth2 Bearer token.
- **No real-time voice audio streaming**: `update_voice_state` (Op 4) performs voice channel signaling only; streaming/receiving Opus audio requires a separate Voice UDP/WebRTC + DAVE E2EE media pipeline.
- **Community-only features**: Welcome Screen, Onboarding, Announcement channels, Forum/Media channels, and Stage channels require the `COMMUNITY` guild feature.

---

## Testing

```bash
cargo test
```

The test suite (`src/` unit tests + `tests/discord_mcp_tests.rs`) verifies:
- Snowflake validation, 14-day bulk-delete window detection, Unicode & custom emoji URL encoding, and 53-bit permission bitfield encoding/decoding (including `PIN_MESSAGES = 1 << 51`).
- Signed Discord CDN URL inspection (`ex`/`is`/`hm`) and 9-style timestamp formatting.
- Bot authorization headers, percent-encoded `X-Audit-Log-Reason`, unauthenticated webhook token isolation, multipart `payload_json` + `files[n]` uploads, automatic `429` rate-limit retries, and enriched Discord API error diagnostics.
- Full mock Discord Gateway WebSocket lifecycle (`Hello` → `Identify` → `READY` → `MESSAGE_CREATE` → **Op 7 `Reconnect`** → **Op 6 `Resume`** → replayed `MESSAGE_CREATE` → `RESUMED`), fatal close code `4014`, and Gateway `INTERACTION_CREATE` auto-deferral.
- Full end-to-end `stdio` MCP JSON-RPC handshake (`initialize` → `notifications/initialized` → `tools/list` → `tools/call`) with zero duplicate tools across all 123 registered tools.
