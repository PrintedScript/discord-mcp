use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::client::DiscordClient;
use crate::permissions::parse_permissions_spec;
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListRolesParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RoleRefParams {
    #[schemars(description = "Snowflake ID of the guild.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the role.")]
    pub role_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteRoleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_ROLES.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the role to delete (must sit strictly below the bot's highest role).")]
    pub role_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateRoleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_ROLES.")]
    pub guild_id: String,
    #[schemars(description = "Role name (default 'new role').")]
    pub name: Option<String>,
    #[schemars(description = "Permissions: decimal bitfield string OR comma-separated names (e.g. 'VIEW_CHANNEL,SEND_MESSAGES,PIN_MESSAGES').")]
    pub permissions: Option<String>,
    #[schemars(description = "RGB color integer (0x000000 to 0xFFFFFF, e.g. 5793266 for Blurple).")]
    pub color: Option<u32>,
    #[schemars(description = "Whether the role is displayed separately in the member sidebar.")]
    pub hoist: Option<bool>,
    #[schemars(description = "Whether anyone can @mention this role.")]
    pub mentionable: Option<bool>,
    #[schemars(description = "Unicode emoji icon (requires ROLE_ICONS guild feature / Boost level 2).")]
    pub unicode_emoji: Option<String>,
    #[schemars(description = "Base64 image data URI for custom role icon (requires ROLE_ICONS).")]
    pub icon: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyRoleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_ROLES.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the role to edit (must sit strictly below the bot's highest role).")]
    pub role_id: String,
    #[schemars(description = "Updated role name.")]
    pub name: Option<String>,
    #[schemars(description = "Updated permissions: decimal bitfield string OR comma-separated permission names.")]
    pub permissions: Option<String>,
    #[schemars(description = "Updated RGB color integer (0 to 16777215).")]
    pub color: Option<u32>,
    #[schemars(description = "Whether the role is hoisted in the member sidebar.")]
    pub hoist: Option<bool>,
    #[schemars(description = "Whether the role is mentionable.")]
    pub mentionable: Option<bool>,
    #[schemars(description = "Unicode emoji icon (or empty string to clear).")]
    pub unicode_emoji: Option<String>,
    #[schemars(description = "Base64 image data URI for role icon (or empty string to clear).")]
    pub icon: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub struct RolePositionItem {
    #[schemars(description = "Role snowflake ID.")]
    pub id: String,
    #[schemars(description = "New hierarchy position (must stay below the bot's highest role).")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<i32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyRolePositionsParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_ROLES.")]
    pub guild_id: String,
    #[schemars(description = "Array of role ID and new position pairs.")]
    pub positions: Vec<RolePositionItem>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[tool_router(router = role_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List all roles in a guild, including @everyone, hierarchy positions, and permission bitfields.")]
    async fn list_roles(
        &self,
        Parameters(params): Parameters<ListRolesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/roles", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Get a single role by guild_id and role_id.")]
    async fn get_role(
        &self,
        Parameters(params): Parameters<RoleRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.role_id, "role_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/roles/{}", params.guild_id, params.role_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create a new role in a guild. Accepts decimal bitfields OR comma-separated permission names. Requires MANAGE_ROLES.")]
    async fn create_role(
        &self,
        Parameters(params): Parameters<CreateRoleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let permissions = match params.permissions.as_deref() {
            Some(spec) => match parse_permissions_spec(spec) {
                Ok(v) => Some(v),
                Err(e) => return err_result(e),
            },
            None => None,
        };
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        insert_opt(&mut body, "permissions", permissions);
        insert_opt(&mut body, "color", params.color);
        insert_opt(&mut body, "hoist", params.hoist);
        insert_opt(&mut body, "mentionable", params.mentionable);
        insert_opt(&mut body, "unicode_emoji", params.unicode_emoji);
        insert_opt(&mut body, "icon", params.icon);

        let path = format!("/guilds/{}/roles", params.guild_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Modify an existing role's name, permissions, color, hoist, mentionable, or icon. Role must sit strictly below the bot's highest role. Requires MANAGE_ROLES.")]
    async fn modify_role(
        &self,
        Parameters(params): Parameters<ModifyRoleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.role_id, "role_id") {
            return err_result(e);
        }
        let permissions = match params.permissions.as_deref() {
            Some(spec) => match parse_permissions_spec(spec) {
                Ok(v) => Some(v),
                Err(e) => return err_result(e),
            },
            None => None,
        };
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        insert_opt(&mut body, "permissions", permissions);
        insert_opt(&mut body, "color", params.color);
        insert_opt(&mut body, "hoist", params.hoist);
        insert_opt(&mut body, "mentionable", params.mentionable);
        if let Some(ue) = params.unicode_emoji {
            body.insert(
                "unicode_emoji".into(),
                if ue.is_empty() { Value::Null } else { Value::String(ue) },
            );
        }
        if let Some(ic) = params.icon {
            body.insert(
                "icon".into(),
                if ic.is_empty() { Value::Null } else { Value::String(ic) },
            );
        }
        let path = format!("/guilds/{}/roles/{}", params.guild_id, params.role_id);
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Reorder role hierarchy positions in a guild. Roles can only be moved below the bot's own highest role. Requires MANAGE_ROLES.")]
    async fn modify_role_positions(
        &self,
        Parameters(params): Parameters<ModifyRolePositionsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        for item in &params.positions {
            if let Err(e) = DiscordClient::validate_snowflake(&item.id, "positions[].id") {
                return err_result(e);
            }
        }
        let payload = serde_json::to_value(&params.positions).unwrap_or(Value::Array(vec![]));
        let path = format!("/guilds/{}/roles", params.guild_id);
        to_tool_result(
            self.client
                .patch(&path, &payload, params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Permanently delete a role from a guild (must sit strictly below the bot's highest role). Requires MANAGE_ROLES.")]
    async fn delete_role(
        &self,
        Parameters(params): Parameters<DeleteRoleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.role_id, "role_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/roles/{}", params.guild_id, params.role_id);
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }
}
