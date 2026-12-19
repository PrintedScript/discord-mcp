use reqwest::Method;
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
use crate::gateway::InteractionAutoDeferConfig;
use crate::server::DiscordMcpServer;
use crate::tools::{
    FileAttachmentInput, build_discord_multipart, err_result, insert_opt, ok_json, to_tool_result,
};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RespondToInteractionParams {
    #[schemars(description = "Snowflake ID of the interaction from an INTERACTION_CREATE event.")]
    pub interaction_id: String,
    #[schemars(description = "Interaction token from INTERACTION_CREATE (initial callback MUST be sent within 3 seconds of receiving the event; tokens remain valid for 15 minutes for edits/followups).")]
    pub interaction_token: String,
    #[schemars(description = "Interaction Callback Type: 4=CHANNEL_MESSAGE_WITH_SOURCE, 5=DEFERRED_CHANNEL_MESSAGE_WITH_SOURCE (thinking...), 6=DEFERRED_UPDATE_MESSAGE (components only), 7=UPDATE_MESSAGE (components only), 8=APPLICATION_COMMAND_AUTOCOMPLETE_RESULT, 9=MODAL, 12=LAUNCH_ACTIVITY (also 1=PONG, 10=PREMIUM_REQUIRED).")]
    pub callback_type: u8,
    #[schemars(description = "If true, passes ?with_response=true so Discord returns the created Interaction Callback Response object instead of 204 No Content.")]
    pub with_response: Option<bool>,
    #[schemars(description = "Optional raw `data` object (overrides/merges with the convenience fields below).")]
    pub data: Option<Value>,
    #[schemars(description = "Message text content (for callback types 4 or 7).")]
    pub content: Option<String>,
    #[schemars(description = "Up to 10 rich Embed objects (for callback types 4 or 7).")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "Components array (for message replies 4/7 OR modal rows when callback_type=9).")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "Message flags bitfield: 64=EPHEMERAL (only visible to invoking user), 4=SUPPRESS_EMBEDS, 32768=IS_COMPONENTS_V2.")]
    pub flags: Option<u32>,
    #[schemars(description = "Allowed mentions object ({parse?, roles?, users?}).")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "Whether the response message is TTS.")]
    pub tts: Option<bool>,
    #[schemars(description = "Native Discord Poll creation object (for callback type 4).")]
    pub poll: Option<Value>,
    #[schemars(description = "For callback_type=8 (AUTOCOMPLETE): up to 25 choice objects ([{name, value}]).")]
    pub choices: Option<Vec<Value>>,
    #[schemars(description = "For callback_type=9 (MODAL): developer-defined custom_id (1-100 chars).")]
    pub modal_custom_id: Option<String>,
    #[schemars(description = "For callback_type=9 (MODAL): title displayed at the top of the modal (max 45 chars).")]
    pub modal_title: Option<String>,
    #[schemars(description = "Optional up to 10 file attachments to upload via multipart/form-data (for callback types 4 or 7).")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageInteractionResponseParams {
    #[schemars(description = "Action on the original interaction response (@original): 'get', 'edit', or 'delete'.")]
    pub action: String,
    #[schemars(description = "Interaction token from INTERACTION_CREATE (valid for 15 minutes).")]
    pub interaction_token: String,
    #[schemars(description = "Optional application_id (auto-resolved from GET /oauth2/applications/@me if omitted).")]
    pub application_id: Option<String>,
    #[schemars(description = "Optional thread_id if the interaction occurred in a thread.")]
    pub thread_id: Option<String>,
    #[schemars(description = "For action='edit': updated message content.")]
    pub content: Option<String>,
    #[schemars(description = "For action='edit': updated embeds array.")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "For action='edit': updated components array.")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "For action='edit': updated message flags (e.g. 32768=IS_COMPONENTS_V2).")]
    pub flags: Option<u32>,
    #[schemars(description = "For action='edit': allowed mentions object.")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "For action='edit': native Poll object.")]
    pub poll: Option<Value>,
    #[schemars(description = "For action='edit': existing attachments to retain ([{id}]) or [] to clear.")]
    pub attachments: Option<Vec<Value>>,
    #[schemars(description = "For action='edit': optional new file attachments to upload via multipart/form-data.")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ManageInteractionFollowupParams {
    #[schemars(description = "Action: 'create' (send a new followup message), 'get', 'edit', or 'delete' (require message_id).")]
    pub action: String,
    #[schemars(description = "Interaction token from INTERACTION_CREATE (valid for 15 minutes).")]
    pub interaction_token: String,
    #[schemars(description = "Optional application_id (auto-resolved from GET /oauth2/applications/@me if omitted).")]
    pub application_id: Option<String>,
    #[schemars(description = "Followup message snowflake ID (required for 'get', 'edit', and 'delete').")]
    pub message_id: Option<String>,
    #[schemars(description = "Optional thread_id to target a thread.")]
    pub thread_id: Option<String>,
    #[schemars(description = "For 'create': wait for message object response (default true).")]
    pub wait: Option<bool>,
    #[schemars(description = "Message text content (for 'create' or 'edit').")]
    pub content: Option<String>,
    #[schemars(description = "Rich embeds array (for 'create' or 'edit').")]
    pub embeds: Option<Vec<Value>>,
    #[schemars(description = "Components array (for 'create' or 'edit').")]
    pub components: Option<Vec<Value>>,
    #[schemars(description = "Message flags bitfield: 64=EPHEMERAL, 4=SUPPRESS_EMBEDS, 32768=IS_COMPONENTS_V2.")]
    pub flags: Option<u32>,
    #[schemars(description = "Allowed mentions object.")]
    pub allowed_mentions: Option<Value>,
    #[schemars(description = "Whether the followup is TTS (for 'create').")]
    pub tts: Option<bool>,
    #[schemars(description = "Native Poll object (for 'create').")]
    pub poll: Option<Value>,
    #[schemars(description = "For 'edit': existing attachments to retain ([{id}]) or [] to clear.")]
    pub attachments: Option<Vec<Value>>,
    #[schemars(description = "Optional up to 10 file attachments to upload via multipart/form-data (for 'create' or 'edit').")]
    pub files: Option<Vec<FileAttachmentInput>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ConfigureInteractionAutoDeferParams {
    #[schemars(description = "Enable or disable automatic deferral of incoming Gateway INTERACTION_CREATE events (prevents Discord's 3-second initial response timeout while an AI agent thinks, giving 15 minutes to reply via manage_interaction_response). Omit to inspect current config.")]
    pub enabled: Option<bool>,
    #[schemars(description = "When enabled, defer with flags=64 (EPHEMERAL, only visible to the invoking user; default false).")]
    pub ephemeral: Option<bool>,
    #[schemars(description = "For Message Components (buttons/selects): 'update' (default, callback type 6 DEFERRED_UPDATE_MESSAGE) or 'reply' (callback type 5 DEFERRED_CHANNEL_MESSAGE_WITH_SOURCE).")]
    pub component_mode: Option<String>,
    #[schemars(description = "Slash command names to EXCLUDE from auto-defer (e.g. commands that must immediately open a Modal via callback_type=9).")]
    pub skip_command_names: Option<Vec<String>>,
    #[schemars(description = "Component/Modal custom_id prefixes to EXCLUDE from auto-defer.")]
    pub skip_custom_id_prefixes: Option<Vec<String>>,
}

#[tool_router(router = interaction_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "Send the initial callback response to a Discord Interaction (slash command, button/select menu, autocomplete, or modal submit). Must be called within 3 seconds of INTERACTION_CREATE. Supports all callback types (4=reply, 5=defer reply, 6=defer component update, 7=update message, 8=autocomplete, 9=open modal, 12=launch activity), file uploads, ephemeral flags (64), and Components v2 (32768).")]
    async fn respond_to_interaction(
        &self,
        Parameters(params): Parameters<RespondToInteractionParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.interaction_id, "interaction_id")
        {
            return err_result(e);
        }
        let token = params.interaction_token.trim();
        if token.is_empty() {
            return err_result(DiscordError::Validation(
                "interaction_token cannot be empty.".into(),
            ));
        }
        if !matches!(params.callback_type, 1 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 12) {
            return err_result(DiscordError::Validation(format!(
                "Invalid callback_type '{}'. Valid Discord Interaction Callback Types: 1 (PONG), 4 (CHANNEL_MESSAGE_WITH_SOURCE), 5 (DEFERRED_CHANNEL_MESSAGE_WITH_SOURCE), 6 (DEFERRED_UPDATE_MESSAGE), 7 (UPDATE_MESSAGE), 8 (AUTOCOMPLETE), 9 (MODAL), 10 (PREMIUM_REQUIRED), 12 (LAUNCH_ACTIVITY).",
                params.callback_type
            )));
        }

        let mut data_map = match params.data {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return err_result(DiscordError::Validation(
                    "data must be a JSON object when provided.".into(),
                ));
            }
            None => Map::new(),
        };

        insert_opt(&mut data_map, "content", params.content);
        insert_opt(&mut data_map, "embeds", params.embeds);
        insert_opt(&mut data_map, "components", params.components);
        insert_opt(&mut data_map, "flags", params.flags);
        insert_opt(&mut data_map, "allowed_mentions", params.allowed_mentions);
        insert_opt(&mut data_map, "tts", params.tts);
        insert_opt(&mut data_map, "poll", params.poll);
        insert_opt(&mut data_map, "choices", params.choices);
        insert_opt(&mut data_map, "custom_id", params.modal_custom_id);
        insert_opt(&mut data_map, "title", params.modal_title);

        let mut body = Map::new();
        body.insert("type".into(), json!(params.callback_type));
        if !data_map.is_empty() {
            body.insert("data".into(), Value::Object(data_map));
        }

        let mut query = Vec::new();
        if params.with_response.unwrap_or(false) {
            query.push(("with_response".into(), "true".into()));
        }
        let query_ref = if query.is_empty() {
            None
        } else {
            Some(query.as_slice())
        };

        let path = format!("/interactions/{}/{token}/callback", params.interaction_id);
        if let Some(files) = params.files {
            if !files.is_empty() {
                let form = match build_discord_multipart(body, files, Some("data")).await {
                    Ok(f) => f,
                    Err(e) => return err_result(e),
                };
                return to_tool_result(
                    self.client
                        .request_multipart(Method::POST, &path, query_ref, form, None, false)
                        .await,
                );
            }
        }

        to_tool_result(
            self.client
                .request_unauthenticated(Method::POST, &path, query_ref, Some(&Value::Object(body)))
                .await,
        )
    }

    #[tool(description = "Get, edit, or delete the original response message (@original) of a Discord Interaction (used to fulfill a deferred response or update an initial reply within the 15-minute token window). Supports multipart file uploads and Components v2.")]
    async fn manage_interaction_response(
        &self,
        Parameters(params): Parameters<ManageInteractionResponseParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = params.interaction_token.trim();
        if token.is_empty() {
            return err_result(DiscordError::Validation(
                "interaction_token cannot be empty.".into(),
            ));
        }
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let mut query = Vec::new();
        if let Some(tid) = params.thread_id {
            if let Err(e) = DiscordClient::validate_snowflake(&tid, "thread_id") {
                return err_result(e);
            }
            query.push(("thread_id".into(), tid));
        }
        let query_ref = if query.is_empty() {
            None
        } else {
            Some(query.as_slice())
        };

        let path = format!("/webhooks/{app_id}/{token}/messages/@original");
        match params.action.to_ascii_lowercase().as_str() {
            "get" => to_tool_result(
                self.client
                    .request_unauthenticated(Method::GET, &path, query_ref, None)
                    .await,
            ),
            "delete" => to_tool_result(
                self.client
                    .request_unauthenticated(Method::DELETE, &path, query_ref, None)
                    .await,
            ),
            "edit" => {
                let mut body = Map::new();
                insert_opt(&mut body, "content", params.content);
                insert_opt(&mut body, "embeds", params.embeds);
                insert_opt(&mut body, "components", params.components);
                insert_opt(&mut body, "flags", params.flags);
                insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
                insert_opt(&mut body, "poll", params.poll);
                insert_opt(&mut body, "attachments", params.attachments);

                if let Some(files) = params.files {
                    if !files.is_empty() {
                        let form = match build_discord_multipart(body, files, None).await {
                            Ok(f) => f,
                            Err(e) => return err_result(e),
                        };
                        return to_tool_result(
                            self.client
                                .request_multipart(
                                    Method::PATCH,
                                    &path,
                                    query_ref,
                                    form,
                                    None,
                                    false,
                                )
                                .await,
                        );
                    }
                }
                to_tool_result(
                    self.client
                        .request_unauthenticated(
                            Method::PATCH,
                            &path,
                            query_ref,
                            Some(&Value::Object(body)),
                        )
                        .await,
                )
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'get', 'edit', or 'delete'."
            ))),
        }
    }

    #[tool(description = "Create, get, edit, or delete followup messages for a Discord Interaction (public or ephemeral via flags=64, supports Components v2 flags=32768 and multipart file uploads within the 15-minute interaction token window).")]
    async fn manage_interaction_followup(
        &self,
        Parameters(params): Parameters<ManageInteractionFollowupParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = params.interaction_token.trim();
        if token.is_empty() {
            return err_result(DiscordError::Validation(
                "interaction_token cannot be empty.".into(),
            ));
        }
        let app_id = match self.resolve_application_id(params.application_id).await {
            Ok(id) => id,
            Err(e) => return err_result(e),
        };
        let mut query = Vec::new();
        if let Some(tid) = params.thread_id {
            if let Err(e) = DiscordClient::validate_snowflake(&tid, "thread_id") {
                return err_result(e);
            }
            query.push(("thread_id".into(), tid));
        }

        match params.action.to_ascii_lowercase().as_str() {
            "create" => {
                query.push(("wait".into(), params.wait.unwrap_or(true).to_string()));
                let mut body = Map::new();
                insert_opt(&mut body, "content", params.content);
                insert_opt(&mut body, "embeds", params.embeds);
                insert_opt(&mut body, "components", params.components);
                insert_opt(&mut body, "flags", params.flags);
                insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
                insert_opt(&mut body, "tts", params.tts);
                insert_opt(&mut body, "poll", params.poll);

                let path = format!("/webhooks/{app_id}/{token}");
                if let Some(files) = params.files {
                    if !files.is_empty() {
                        let form = match build_discord_multipart(body, files, None).await {
                            Ok(f) => f,
                            Err(e) => return err_result(e),
                        };
                        return to_tool_result(
                            self.client
                                .request_multipart(
                                    Method::POST,
                                    &path,
                                    Some(&query),
                                    form,
                                    None,
                                    false,
                                )
                                .await,
                        );
                    }
                }
                to_tool_result(
                    self.client
                        .request_unauthenticated(
                            Method::POST,
                            &path,
                            Some(&query),
                            Some(&Value::Object(body)),
                        )
                        .await,
                )
            }
            action @ ("get" | "edit" | "delete") => {
                let mid = match params.message_id {
                    Some(id) => id,
                    None => {
                        return err_result(DiscordError::Validation(format!(
                            "message_id is required when action='{action}'."
                        )));
                    }
                };
                if let Err(e) = DiscordClient::validate_snowflake(&mid, "message_id") {
                    return err_result(e);
                }
                let query_ref = if query.is_empty() {
                    None
                } else {
                    Some(query.as_slice())
                };
                let path = format!("/webhooks/{app_id}/{token}/messages/{mid}");

                match action {
                    "get" => to_tool_result(
                        self.client
                            .request_unauthenticated(Method::GET, &path, query_ref, None)
                            .await,
                    ),
                    "delete" => to_tool_result(
                        self.client
                            .request_unauthenticated(Method::DELETE, &path, query_ref, None)
                            .await,
                    ),
                    "edit" => {
                        let mut body = Map::new();
                        insert_opt(&mut body, "content", params.content);
                        insert_opt(&mut body, "embeds", params.embeds);
                        insert_opt(&mut body, "components", params.components);
                        insert_opt(&mut body, "flags", params.flags);
                        insert_opt(&mut body, "allowed_mentions", params.allowed_mentions);
                        insert_opt(&mut body, "attachments", params.attachments);

                        if let Some(files) = params.files {
                            if !files.is_empty() {
                                let form = match build_discord_multipart(body, files, None).await {
                                    Ok(f) => f,
                                    Err(e) => return err_result(e),
                                };
                                return to_tool_result(
                                    self.client
                                        .request_multipart(
                                            Method::PATCH,
                                            &path,
                                            query_ref,
                                            form,
                                            None,
                                            false,
                                        )
                                        .await,
                                );
                            }
                        }
                        to_tool_result(
                            self.client
                                .request_unauthenticated(
                                    Method::PATCH,
                                    &path,
                                    query_ref,
                                    Some(&Value::Object(body)),
                                )
                                .await,
                        )
                    }
                    _ => unreachable!(),
                }
            }
            other => err_result(DiscordError::Validation(format!(
                "Invalid action '{other}'. Expected 'create', 'get', 'edit', or 'delete'."
            ))),
        }
    }

    #[tool(description = "Configure or inspect automatic Gateway deferral for incoming INTERACTION_CREATE events. When enabled, the Gateway engine automatically acknowledges slash commands, buttons, select menus, and modals within milliseconds (avoiding Discord's 3-second timeout) so the AI agent has 15 minutes to reply via manage_interaction_response or manage_interaction_followup.")]
    async fn configure_interaction_auto_defer(
        &self,
        Parameters(params): Parameters<ConfigureInteractionAutoDeferParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut cfg: InteractionAutoDeferConfig = self.gateway.get_auto_defer_config().await;
        if let Some(en) = params.enabled {
            cfg.enabled = en;
        }
        if let Some(eph) = params.ephemeral {
            cfg.ephemeral = eph;
        }
        if let Some(mode) = params.component_mode {
            let m = mode.trim().to_ascii_lowercase();
            if !matches!(m.as_str(), "update" | "reply") {
                return err_result(DiscordError::Validation(format!(
                    "Invalid component_mode '{m}'. Expected 'update' (type 6) or 'reply' (type 5)."
                )));
            }
            cfg.component_mode = m;
        }
        if let Some(cmds) = params.skip_command_names {
            cfg.skip_command_names = cmds;
        }
        if let Some(prefixes) = params.skip_custom_id_prefixes {
            cfg.skip_custom_id_prefixes = prefixes;
        }

        let updated = self.gateway.set_auto_defer_config(cfg).await;
        ok_json(&json!({
            "ok": true,
            "interaction_auto_defer": updated,
            "note": "Autocomplete interactions (type 4) are never auto-deferred. Excluded commands/custom_ids can still open Modals directly via respond_to_interaction(callback_type=9)."
        }))
    }
}
