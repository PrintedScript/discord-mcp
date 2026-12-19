use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::client::DiscordClient;
use crate::error::DiscordError;
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListGuildTemplatesParams {
    #[schemars(description = "List all templates for this guild_id (requires MANAGE_GUILD). Mutually exclusive with template_code.")]
    pub guild_id: Option<String>,
    #[schemars(description = "Fetch a single template snapshot by its public template_code. Mutually exclusive with guild_id.")]
    pub template_code: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageGuildTemplateParams {
    #[schemars(description = "Action: 'create', 'sync', 'modify', 'delete', or 'create_guild_from_template' (bot must be in <10 guilds).")]
    pub action: String,
    #[schemars(description = "Guild snowflake ID (required for 'create', 'sync', 'modify', 'delete').")]
    pub guild_id: Option<String>,
    #[schemars(description = "Template code (required for 'sync', 'modify', 'delete', 'create_guild_from_template').")]
    pub template_code: Option<String>,
    #[schemars(description = "Template name (or new guild name for create_guild_from_template).")]
    pub name: Option<String>,
    #[schemars(description = "Template description (max 120 chars; for 'create'/'modify').")]
    pub description: Option<String>,
    #[schemars(description = "Base64 image data URI for new guild icon (for 'create_guild_from_template').")]
    pub icon: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageGuildIntegrationsParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "Action: 'list' or 'delete'.")]
    pub action: String,
    #[schemars(description = "Integration snowflake ID (required when action='delete').")]
    pub integration_id: Option<String>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListAppCommandsParams {
    #[schemars(description = "Optional application_id (if omitted, automatically resolves from GET /oauth2/applications/@me).")]
    pub application_id: Option<String>,
    #[schemars(description = "Optional guild_id. If supplied, lists guild-scoped commands; if omitted, lists global commands.")]
    pub guild_id: Option<String>,
    #[schemars(description = "Include localization dictionaries (default false).")]
    pub with_localizations: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageAppCommandParams {
    #[schemars(description = "Action: 'create', 'edit', 'delete', or 'bulk_overwrite'.")]
    pub action: String,
    #[schemars(description = "Optional application_id (if omitted, automatically resolves from GET /oauth2/applications/@me).")]
    pub application_id: Option<String>,
    #[schemars(description = "Optional guild_id. Supply for instant guild-scoped updates; omit for global commands (up to 1h cache propagation).")]
    pub guild_id: Option<String>,
    #[schemars(description = "Command snowflake ID (required for 'edit' and 'delete').")]
    pub command_id: Option<String>,
    #[schemars(description = "For 'create'/'edit': command JSON object ({name, description, type?, options?, default_member_permissions?, dm_permission?, contexts?, integration_types?}). For 'bulk_overwrite': JSON array of command objects.")]
    pub payload: Option<Value>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageApplicationMetadataParams {
    #[schemars(description = "Action: 'get' (GET /applications/@me) or 'modify' (PATCH /applications/@me).")]
    pub action: String,
    #[schemars(description = "For 'modify': app description (max 400 chars).")]
    pub description: Option<String>,
    #[schemars(description = "For 'modify': default custom authorization URL (or empty string to clear).")]
    pub custom_install_url: Option<String>,
    #[schemars(description = "For 'modify': Linked Roles verification URL (or empty string to clear).")]
    pub role_connections_verification_url: Option<String>,
    #[schemars(description = "For 'modify': default in-app install_params object ({scopes, permissions}).")]
    pub install_params: Option<Value>,
    #[schemars(description = "For 'modify': integration_types_config object (guild/user install contexts).")]
    pub integration_types_config: Option<Value>,
    #[schemars(description = "For 'modify': application flags bitfield (limited mutable flags).")]
    pub flags: Option<u64>,
    #[schemars(description = "For 'modify': base64 image data URI for app icon (or empty string to clear).")]
    pub icon: Option<String>,
    #[schemars(description = "For 'modify': base64 image data URI for app cover image (or empty string to clear).")]
    pub cover_image: Option<String>,
    #[schemars(description = "For 'modify': HTTP interactions endpoint URL (or empty string to clear).")]
    pub interactions_endpoint_url: Option<String>,
    #[schemars(description = "For 'modify': up to 5 tags (1-20 chars each) describing the app.")]
    pub tags: Option<Vec<String>>,
    #[schemars(description = "For 'modify': public URL for outgoing event webhooks (or empty string to clear).")]
    pub event_webhooks_url: Option<String>,
    #[schemars(description = "For 'modify': event webhooks status (1=DISABLED, 2=ENABLED).")]
    pub event_webhooks_status: Option<u8>,
    #[schemars(description = "For 'modify': list of subscribed webhook event types.")]
    pub event_webhooks_types: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageRoleConnectionMetadataParams {
    #[schemars(description = "Action: 'get' or 'update' (replaces all Linked Roles metadata records for this application).")]
    pub action: String,
    #[schemars(description = "Optional application_id (auto-resolved if omitted).")]
    pub application_id: Option<String>,
    #[schemars(description = "For action='update': array of 0-5 Role Connection Metadata objects ({type: 1..=8, key, name, description, name_localizations?, description_localizations?}). Types: 1=INTEGER_LESS_THAN_OR_EQUAL, 2=INTEGER_GREATER_THAN_OR_EQUAL, 3=INTEGER_EQUAL, 4=INTEGER_NOT_EQUAL, 5=DATETIME_LESS_THAN_OR_EQUAL, 6=DATETIME_GREATER_THAN_OR_EQUAL, 7=BOOLEAN_EQUAL, 8=BOOLEAN_NOT_EQUAL.")]
    pub records: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetAppCommandPermissionsParams {
    #[schemars(description = "Snowflake ID of the guild to inspect command permission overrides in.")]
    pub guild_id: String,
    #[schemars(description = "Optional application_id (auto-resolved if omitted).")]
    pub application_id: Option<String>,
    #[schemars(description = "Optional command_id. If provided, fetches permissions for that single command; if omitted, fetches all guild command permission overrides for this app.")]
    pub command_id: Option<String>,
}

impl DiscordMcpServer {
    pub(crate) async fn resolve_application_id(
        &self,
        provided: Option<String>,
    ) -> Result<String, DiscordError> {
        if let Some(id) = provided {
            DiscordClient::validate_snowflake(&id, "application_id")?;
            return Ok(id);
        }
        let app = self.client.get("/oauth2/applications/@me", None).await?;
        app.get("id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
            .ok_or_else(|| {
                DiscordError::Api {
                    status: 500,
                    code: None,
                    message: "Could not determine application_id from /oauth2/applications/@me".into(),
                    details: None,
                    hint: Some("Pass application_id explicitly.".into()),
                }
            })
    }
}

#[tool_router(router = admin_apps_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List all server templates in a guild (guild_id) or inspect a public template snapshot by template_code.")]
    async fn list_guild_templates(
        &self,
        Parameters(params): Parameters<ListGuildTemplatesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match (params.guild_id, params.template_code) {
            (Some(gid), None) => {
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                format!("/guilds/{gid}/templates")
            }
            (None, Some(code)) => {
                let c = code.trim();
                if c.is_empty() || c.contains('/') {
                    return err_result(DiscordError::Validation("Invalid template_code.".into()));
                }
                format!("/guilds/templates/{c}")
            }
            _ => {
                return err_result(DiscordError::Validation(
                    "Provide exactly one of guild_id or template_code.".into(),
                ));
            }
        };
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create, sync, modify, or delete a guild template, or create a brand-new server from a template (bot must be in <10 guilds).")]
    async fn manage_guild_template(
        &self,
        Parameters(params): Parameters<ManageGuildTemplateParams>,
    ) -> Result<CallToolResult, ErrorData> {
        match params.action.to_ascii_lowercase().as_str() {
            "create" => {
                let gid = match params.guild_id {
                    Some(g) => g,
                    None => {
                        return err_result(DiscordError::Validation(
                            "guild_id is required for action='create'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name is required for action='create'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("name".into(), Value::String(name));
                insert_opt(&mut body, "description", params.description);
                let path = format!("/guilds/{gid}/templates");
                to_tool_result(self.client.post(&path, Some(&Value::Object(body)), None).await)
            }
            "sync" => {
                let (gid, code) = match (params.guild_id, params.template_code) {
                    (Some(g), Some(c)) => (g, c),
                    _ => {
                        return err_result(DiscordError::Validation(
                            "guild_id and template_code are required for action='sync'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{gid}/templates/{}", code.trim());
                to_tool_result(self.client.put(&path, None, None).await)
            }
            "modify" => {
                let (gid, code) = match (params.guild_id, params.template_code) {
                    (Some(g), Some(c)) => (g, c),
                    _ => {
                        return err_result(DiscordError::Validation(
                            "guild_id and template_code are required for action='modify'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                let mut body = Map::new();
                insert_opt(&mut body, "name", params.name);
                insert_opt(&mut body, "description", params.description);
                let path = format!("/guilds/{gid}/templates/{}", code.trim());
                to_tool_result(self.client.patch(&path, &Value::Object(body), None).await)
            }
            "delete" => {
                let (gid, code) = match (params.guild_id, params.template_code) {
                    (Some(g), Some(c)) => (g, c),
                    _ => {
                        return err_result(DiscordError::Validation(
                            "guild_id and template_code are required for action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{gid}/templates/{}", code.trim());
                to_tool_result(self.client.delete(&path, None).await)
            }
            "create_guild_from_template" => {
                let code = match params.template_code {
                    Some(c) => c,
                    None => {
                        return err_result(DiscordError::Validation(
                            "template_code is required for action='create_guild_from_template'.".into(),
                        ));
                    }
                };
                let name = match params.name {
                    Some(n) => n,
                    None => {
                        return err_result(DiscordError::Validation(
                            "name (new guild name) is required for action='create_guild_from_template'.".into(),
                        ));
                    }
                };
                let mut body = Map::new();
                body.insert("name".into(), Value::String(name));
                insert_opt(&mut body, "icon", params.icon);
                let path = format!("/guilds/templates/{}", code.trim());
                to_tool_result(self.client.post(&path, Some(&Value::Object(body)), None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'create', 'sync', 'modify', 'delete', or 'create_guild_from_template'."
            ))),
        }
    }

    #[tool(description = "List or delete third-party integrations in a guild. Requires MANAGE_GUILD.")]
    async fn manage_guild_integrations(
        &self,
        Parameters(params): Parameters<ManageGuildIntegrationsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        match params.action.to_ascii_lowercase().as_str() {
            "list" => {
                let path = format!("/guilds/{}/integrations", params.guild_id);
                to_tool_result(self.client.get(&path, None).await)
            }
            "delete" => {
                let iid = match params.integration_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "integration_id is required when action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&iid, "integration_id") {
                    return err_result(e);
                }
                let path = format!("/guilds/{}/integrations/{iid}", params.guild_id);
                to_tool_result(
                    self.client
                        .delete(&path, params.audit_log_reason.as_deref())
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'list' or 'delete'."
            ))),
        }
    }

    #[tool(description = "List Global or Guild-scoped Application Commands (slash commands and context menus) registered for this bot.")]
    async fn list_application_commands(
        &self,
        Parameters(params): Parameters<ListAppCommandsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let path = match params.guild_id {
            Some(gid) => {
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                format!("/applications/{app_id}/guilds/{gid}/commands")
            }
            None => format!("/applications/{app_id}/commands"),
        };
        let mut query = Vec::new();
        if let Some(wl) = params.with_localizations {
            query.push(("with_localizations".into(), wl.to_string()));
        }
        to_tool_result(self.client.get(&path, Some(&query)).await)
    }

    #[tool(description = "Create, edit, delete, or bulk-overwrite Global or Guild Application Commands (slash commands, user/message context menus) for this bot.")]
    async fn manage_application_command(
        &self,
        Parameters(params): Parameters<ManageAppCommandParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let base_path = match params.guild_id {
            Some(gid) => {
                if let Err(e) = DiscordClient::validate_snowflake(&gid, "guild_id") {
                    return err_result(e);
                }
                format!("/applications/{app_id}/guilds/{gid}/commands")
            }
            None => format!("/applications/{app_id}/commands"),
        };
        match params.action.to_ascii_lowercase().as_str() {
            "create" => {
                let payload = match params.payload {
                    Some(p) => p,
                    None => {
                        return err_result(DiscordError::Validation(
                            "payload (command JSON object) is required for action='create'.".into(),
                        ));
                    }
                };
                to_tool_result(self.client.post(&base_path, Some(&payload), None).await)
            }
            "edit" => {
                let cid = match params.command_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "command_id is required for action='edit'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "command_id") {
                    return err_result(e);
                }
                let payload = match params.payload {
                    Some(p) => p,
                    None => {
                        return err_result(DiscordError::Validation(
                            "payload (partial command JSON object) is required for action='edit'.".into(),
                        ));
                    }
                };
                let path = format!("{base_path}/{cid}");
                to_tool_result(self.client.patch(&path, &payload, None).await)
            }
            "delete" => {
                let cid = match params.command_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(
                            "command_id is required for action='delete'.".into(),
                        ));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "command_id") {
                    return err_result(e);
                }
                let path = format!("{base_path}/{cid}");
                to_tool_result(self.client.delete(&path, None).await)
            }
            "bulk_overwrite" => {
                let payload = match params.payload {
                    Some(p) if p.is_array() => p,
                    _ => {
                        return err_result(DiscordError::Validation(
                            "payload must be a JSON array of command objects for action='bulk_overwrite'.".into(),
                        ));
                    }
                };
                to_tool_result(self.client.put(&base_path, Some(&payload), None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'create', 'edit', 'delete', or 'bulk_overwrite'."
            ))),
        }
    }

    #[tool(description = "Get or edit the current Discord application's metadata (description, tags, icon, cover image, custom install URL, Linked Roles verification URL, install params, interactions/event webhook URLs).")]
    async fn manage_application_metadata(
        &self,
        Parameters(params): Parameters<ManageApplicationMetadataParams>,
    ) -> Result<CallToolResult, ErrorData> {
        match params.action.to_ascii_lowercase().as_str() {
            "get" => to_tool_result(self.client.get("/applications/@me", None).await),
            "modify" => {
                let mut body = Map::new();
                insert_opt(&mut body, "description", params.description);
                if let Some(u) = params.custom_install_url {
                    body.insert(
                        "custom_install_url".into(),
                        if u.is_empty() { Value::Null } else { Value::String(u) },
                    );
                }
                if let Some(u) = params.role_connections_verification_url {
                    body.insert(
                        "role_connections_verification_url".into(),
                        if u.is_empty() { Value::Null } else { Value::String(u) },
                    );
                }
                insert_opt(&mut body, "install_params", params.install_params);
                insert_opt(
                    &mut body,
                    "integration_types_config",
                    params.integration_types_config,
                );
                insert_opt(&mut body, "flags", params.flags);
                if let Some(ic) = params.icon {
                    body.insert(
                        "icon".into(),
                        if ic.is_empty() { Value::Null } else { Value::String(ic) },
                    );
                }
                if let Some(ci) = params.cover_image {
                    body.insert(
                        "cover_image".into(),
                        if ci.is_empty() { Value::Null } else { Value::String(ci) },
                    );
                }
                if let Some(iu) = params.interactions_endpoint_url {
                    body.insert(
                        "interactions_endpoint_url".into(),
                        if iu.is_empty() { Value::Null } else { Value::String(iu) },
                    );
                }
                insert_opt(&mut body, "tags", params.tags);
                if let Some(eu) = params.event_webhooks_url {
                    body.insert(
                        "event_webhooks_url".into(),
                        if eu.is_empty() { Value::Null } else { Value::String(eu) },
                    );
                }
                insert_opt(&mut body, "event_webhooks_status", params.event_webhooks_status);
                insert_opt(&mut body, "event_webhooks_types", params.event_webhooks_types);

                to_tool_result(
                    self.client
                        .patch("/applications/@me", &Value::Object(body), None)
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get' or 'modify'."
            ))),
        }
    }

    #[tool(description = "Get or update Linked Roles connection metadata schema records (0-5 records) for this Discord application.")]
    async fn manage_role_connection_metadata(
        &self,
        Parameters(params): Parameters<ManageRoleConnectionMetadataParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let path = format!("/applications/{app_id}/role-connections/metadata");
        match params.action.to_ascii_lowercase().as_str() {
            "get" => to_tool_result(self.client.get(&path, None).await),
            "update" => {
                let records = match params.records {
                    Some(r) => {
                        if r.len() > 5 {
                            return err_result(DiscordError::Validation(
                                "Discord allows at most 5 role connection metadata records per application.".into(),
                            ));
                        }
                        Value::Array(r)
                    }
                    None => {
                        return err_result(DiscordError::Validation(
                            "records array (0-5 metadata objects) is required when action='update'.".into(),
                        ));
                    }
                };
                to_tool_result(self.client.put(&path, Some(&records), None).await)
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get' or 'update'."
            ))),
        }
    }

    #[tool(description = "Read per-guild Application Command permission overrides for all commands (when command_id is omitted) or a single command. Note: editing command permissions requires a user OAuth2 Bearer token, not a bot token.")]
    async fn get_application_command_permissions(
        &self,
        Parameters(params): Parameters<GetAppCommandPermissionsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let path = match params.command_id {
            Some(cid) => {
                if let Err(e) = DiscordClient::validate_snowflake(&cid, "command_id") {
                    return err_result(e);
                }
                format!(
                    "/applications/{app_id}/guilds/{}/commands/{cid}/permissions",
                    params.guild_id
                )
            }
            None => format!(
                "/applications/{app_id}/guilds/{}/commands/permissions",
                params.guild_id
            ),
        };
        to_tool_result(self.client.get(&path, None).await)
    }
}
