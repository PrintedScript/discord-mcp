use serde::Serialize;

use crate::error::DiscordError;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct PermissionInfo {
    pub name: &'static str,
    pub bit: u32,
    pub value: u64,
    pub description: &'static str,
}

/// Complete Discord API v10 permission bitflags (0..=52), including PIN_MESSAGES (1 << 51)
/// and BYPASS_SLOWMODE (1 << 52).
pub const ALL_PERMISSIONS: &[PermissionInfo] = &[
    PermissionInfo { name: "CREATE_INSTANT_INVITE", bit: 0, value: 1 << 0, description: "Create invitations to the guild" },
    PermissionInfo { name: "KICK_MEMBERS", bit: 1, value: 1 << 1, description: "Kick members below bot's highest role" },
    PermissionInfo { name: "BAN_MEMBERS", bit: 2, value: 1 << 2, description: "Ban/unban members below bot's highest role" },
    PermissionInfo { name: "ADMINISTRATOR", bit: 3, value: 1 << 3, description: "All permissions and bypass channel overwrites (use sparingly)" },
    PermissionInfo { name: "MANAGE_CHANNELS", bit: 4, value: 1 << 4, description: "Create, edit, reorder, and delete channels" },
    PermissionInfo { name: "MANAGE_GUILD", bit: 5, value: 1 << 5, description: "Edit guild settings, AutoMod, templates, invites, onboarding, incident actions" },
    PermissionInfo { name: "ADD_REACTIONS", bit: 6, value: 1 << 6, description: "Add reactions to messages" },
    PermissionInfo { name: "VIEW_AUDIT_LOG", bit: 7, value: 1 << 7, description: "View guild audit logs" },
    PermissionInfo { name: "PRIORITY_SPEAKER", bit: 8, value: 1 << 8, description: "Use priority speaker in voice channels" },
    PermissionInfo { name: "STREAM", bit: 9, value: 1 << 9, description: "Stream video in voice channels" },
    PermissionInfo { name: "VIEW_CHANNEL", bit: 10, value: 1 << 10, description: "View text, voice, forum, and stage channels" },
    PermissionInfo { name: "SEND_MESSAGES", bit: 11, value: 1 << 11, description: "Send messages in channels and create forum posts" },
    PermissionInfo { name: "SEND_TTS_MESSAGES", bit: 12, value: 1 << 12, description: "Send text-to-speech messages" },
    PermissionInfo { name: "MANAGE_MESSAGES", bit: 13, value: 1 << 13, description: "Delete others' messages, bulk-delete, clear reactions, crosspost" },
    PermissionInfo { name: "EMBED_LINKS", bit: 14, value: 1 << 14, description: "Auto-embed links and send rich embeds" },
    PermissionInfo { name: "ATTACH_FILES", bit: 15, value: 1 << 15, description: "Upload images and files" },
    PermissionInfo { name: "READ_MESSAGE_HISTORY", bit: 16, value: 1 << 16, description: "Read previous messages in channels" },
    PermissionInfo { name: "MENTION_EVERYONE", bit: 17, value: 1 << 17, description: "Use @everyone, @here, and mention all roles" },
    PermissionInfo { name: "USE_EXTERNAL_EMOJIS", bit: 18, value: 1 << 18, description: "Use custom emojis from other servers" },
    PermissionInfo { name: "VIEW_GUILD_INSIGHTS", bit: 19, value: 1 << 19, description: "View guild insights" },
    PermissionInfo { name: "CONNECT", bit: 20, value: 1 << 20, description: "Connect to voice channels" },
    PermissionInfo { name: "SPEAK", bit: 21, value: 1 << 21, description: "Speak in voice channels" },
    PermissionInfo { name: "MUTE_MEMBERS", bit: 22, value: 1 << 22, description: "Server-mute members in voice channels" },
    PermissionInfo { name: "DEAFEN_MEMBERS", bit: 23, value: 1 << 23, description: "Server-deafen members in voice channels" },
    PermissionInfo { name: "MOVE_MEMBERS", bit: 24, value: 1 << 24, description: "Move or disconnect members across voice channels" },
    PermissionInfo { name: "USE_VAD", bit: 25, value: 1 << 25, description: "Use voice-activity detection in voice channels" },
    PermissionInfo { name: "CHANGE_NICKNAME", bit: 26, value: 1 << 26, description: "Change own nickname" },
    PermissionInfo { name: "MANAGE_NICKNAMES", bit: 27, value: 1 << 27, description: "Modify nicknames of other members" },
    PermissionInfo { name: "MANAGE_ROLES", bit: 28, value: 1 << 28, description: "Create/edit/delete roles below highest role and edit channel overwrites" },
    PermissionInfo { name: "MANAGE_WEBHOOKS", bit: 29, value: 1 << 29, description: "Manage webhooks and follow announcement channels" },
    PermissionInfo { name: "MANAGE_GUILD_EXPRESSIONS", bit: 30, value: 1 << 30, description: "Edit/delete any guild emojis, stickers, and soundboard sounds" },
    PermissionInfo { name: "USE_APPLICATION_COMMANDS", bit: 31, value: 1 << 31, description: "Use slash commands and context menu commands" },
    PermissionInfo { name: "REQUEST_TO_SPEAK", bit: 32, value: 1 << 32, description: "Request to speak in Stage channels" },
    PermissionInfo { name: "MANAGE_EVENTS", bit: 33, value: 1 << 33, description: "Edit/delete scheduled events" },
    PermissionInfo { name: "MANAGE_THREADS", bit: 34, value: 1 << 34, description: "Delete, archive, lock, and view all private threads" },
    PermissionInfo { name: "CREATE_PUBLIC_THREADS", bit: 35, value: 1 << 35, description: "Create public and announcement threads" },
    PermissionInfo { name: "CREATE_PRIVATE_THREADS", bit: 36, value: 1 << 36, description: "Create private threads" },
    PermissionInfo { name: "USE_EXTERNAL_STICKERS", bit: 37, value: 1 << 37, description: "Use custom stickers from other servers" },
    PermissionInfo { name: "SEND_MESSAGES_IN_THREADS", bit: 38, value: 1 << 38, description: "Send messages inside threads" },
    PermissionInfo { name: "USE_EMBEDDED_ACTIVITIES", bit: 39, value: 1 << 39, description: "Launch Activities in voice channels" },
    PermissionInfo { name: "MODERATE_MEMBERS", bit: 40, value: 1 << 40, description: "Timeout members for up to 28 days" },
    PermissionInfo { name: "VIEW_CREATOR_MONETIZATION_ANALYTICS", bit: 41, value: 1 << 41, description: "View role subscription insights" },
    PermissionInfo { name: "USE_SOUNDBOARD", bit: 42, value: 1 << 42, description: "Play soundboard sounds in voice channels" },
    PermissionInfo { name: "CREATE_GUILD_EXPRESSIONS", bit: 43, value: 1 << 43, description: "Create emojis, stickers, and soundboard sounds" },
    PermissionInfo { name: "CREATE_EVENTS", bit: 44, value: 1 << 44, description: "Create scheduled events" },
    PermissionInfo { name: "USE_EXTERNAL_SOUNDS", bit: 45, value: 1 << 45, description: "Use soundboard sounds from other guilds" },
    PermissionInfo { name: "SEND_VOICE_MESSAGES", bit: 46, value: 1 << 46, description: "Send voice messages" },
    PermissionInfo { name: "SEND_POLLS", bit: 49, value: 1 << 49, description: "Send native polls" },
    PermissionInfo { name: "USE_EXTERNAL_APPS", bit: 50, value: 1 << 50, description: "Allow user-installed apps to respond publicly" },
    PermissionInfo { name: "PIN_MESSAGES", bit: 51, value: 1 << 51, description: "Pin and unpin messages (split from MANAGE_MESSAGES on Jan 12, 2026)" },
    PermissionInfo { name: "BYPASS_SLOWMODE", bit: 52, value: 1 << 52, description: "Bypass channel slowmode limits" },
];

/// Parses either a decimal bitfield string (e.g. `"268435456"`) or a comma-separated list of
/// permission names (e.g. `"VIEW_CHANNEL,SEND_MESSAGES,PIN_MESSAGES"`) into a decimal bitfield string.
pub fn parse_permissions_spec(spec: &str) -> Result<String, DiscordError> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok("0".to_string());
    }
    if let Ok(bits) = trimmed.parse::<u64>() {
        return Ok(bits.to_string());
    }
    let mut combined: u64 = 0;
    for raw in trimmed.split(',') {
        let token = raw.trim().to_ascii_uppercase();
        if token.is_empty() {
            continue;
        }
        let info = ALL_PERMISSIONS
            .iter()
            .find(|p| p.name == token)
            .ok_or_else(|| {
                DiscordError::Validation(format!(
                    "Unknown Discord permission name '{token}'. Use a numeric bitfield or call get_discord_bot_capabilities to see valid permission names."
                ))
            })?;
        combined |= info.value;
    }
    Ok(combined.to_string())
}

/// Decodes a numeric bitfield into a list of permission names.
pub fn decode_permissions(bitfield: u64) -> Vec<&'static str> {
    ALL_PERMISSIONS
        .iter()
        .filter(|p| (bitfield & p.value) != 0)
        .map(|p| p.name)
        .collect()
}

/// Encodes a list of permission names into a numeric bitfield.
pub fn encode_permissions(names: &[String]) -> Result<u64, DiscordError> {
    let joined = names.join(",");
    let parsed = parse_permissions_spec(&joined)?;
    parsed
        .parse::<u64>()
        .map_err(|e| DiscordError::Validation(format!("Invalid bitfield: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_decodes_permissions() {
        let spec = parse_permissions_spec("VIEW_CHANNEL, SEND_MESSAGES, PIN_MESSAGES").unwrap();
        let bits: u64 = spec.parse().unwrap();
        assert_eq!(bits, (1 << 10) | (1 << 11) | (1 << 51));
        let decoded = decode_permissions(bits);
        assert_eq!(decoded, vec!["VIEW_CHANNEL", "SEND_MESSAGES", "PIN_MESSAGES"]);
    }

    #[test]
    fn passes_through_numeric_bitfield() {
        assert_eq!(parse_permissions_spec("268435456").unwrap(), "268435456");
    }

    #[test]
    fn rejects_unknown_permission_name() {
        assert!(parse_permissions_spec("NOT_A_REAL_PERM").is_err());
    }
}
