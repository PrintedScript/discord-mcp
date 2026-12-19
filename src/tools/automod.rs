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
use crate::server::DiscordMcpServer;
use crate::tools::{err_result, insert_opt, to_tool_result};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListAutoModRulesParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AutoModRuleRefParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the AutoMod rule.")]
    pub rule_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteAutoModRuleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the AutoMod rule to delete.")]
    pub rule_id: String,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateAutoModRuleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "Rule name (1-100 characters).")]
    pub name: String,
    #[schemars(description = "Event type: 1=MESSAGE_SEND, 2=MEMBER_UPDATE.")]
    pub event_type: u8,
    #[schemars(description = "Trigger type: 1=KEYWORD, 3=SPAM, 4=KEYWORD_PRESET, 5=MENTION_SPAM, 6=MEMBER_PROFILE.")]
    pub trigger_type: u8,
    #[schemars(description = "Trigger metadata object (e.g. {keyword_filter, regex_patterns, presets, allow_list, mention_total_limit, mention_raid_protection_enabled}).")]
    pub trigger_metadata: Option<Value>,
    #[schemars(description = "Actions executed on trigger: array of {type: 1=BLOCK_MESSAGE|2=SEND_ALERT_MESSAGE|3=TIMEOUT|4=BLOCK_MEMBER_INTERACTION, metadata?}.")]
    pub actions: Vec<Value>,
    #[schemars(description = "Whether the rule is enabled (default true).")]
    pub enabled: Option<bool>,
    #[schemars(description = "Up to 20 role snowflake IDs exempt from this rule.")]
    pub exempt_roles: Option<Vec<String>>,
    #[schemars(description = "Up to 50 channel snowflake IDs exempt from this rule.")]
    pub exempt_channels: Option<Vec<String>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ModifyAutoModRuleParams {
    #[schemars(description = "Snowflake ID of the guild. Requires MANAGE_GUILD.")]
    pub guild_id: String,
    #[schemars(description = "Snowflake ID of the AutoMod rule to update.")]
    pub rule_id: String,
    #[schemars(description = "Updated rule name.")]
    pub name: Option<String>,
    #[schemars(description = "Updated event_type (1=MESSAGE_SEND, 2=MEMBER_UPDATE).")]
    pub event_type: Option<u8>,
    #[schemars(description = "Updated trigger_metadata object.")]
    pub trigger_metadata: Option<Value>,
    #[schemars(description = "Updated actions array.")]
    pub actions: Option<Vec<Value>>,
    #[schemars(description = "Whether the rule is enabled.")]
    pub enabled: Option<bool>,
    #[schemars(description = "Updated exempt role snowflake IDs (max 20).")]
    pub exempt_roles: Option<Vec<String>>,
    #[schemars(description = "Updated exempt channel snowflake IDs (max 50).")]
    pub exempt_channels: Option<Vec<String>>,
    #[schemars(description = "Optional reason recorded in the guild Audit Log.")]
    pub audit_log_reason: Option<String>,
}

#[tool_router(router = automod_tools, vis = "pub(crate)")]
impl DiscordMcpServer {
    #[tool(description = "List all Auto Moderation rules configured for a guild. Requires MANAGE_GUILD.")]
    async fn list_automod_rules(
        &self,
        Parameters(params): Parameters<ListAutoModRulesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let path = format!("/guilds/{}/auto-moderation/rules", params.guild_id);
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Get a single Auto Moderation rule by guild_id and rule_id. Requires MANAGE_GUILD.")]
    async fn get_automod_rule(
        &self,
        Parameters(params): Parameters<AutoModRuleRefParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.rule_id, "rule_id") {
            return err_result(e);
        }
        let path = format!(
            "/guilds/{}/auto-moderation/rules/{}",
            params.guild_id, params.rule_id
        );
        to_tool_result(self.client.get(&path, None).await)
    }

    #[tool(description = "Create a new Auto Moderation rule (keyword filter, spam, preset, mention spam, or member profile) with block/alert/timeout actions. Requires MANAGE_GUILD.")]
    async fn create_automod_rule(
        &self,
        Parameters(params): Parameters<CreateAutoModRuleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        body.insert("name".into(), Value::String(params.name));
        body.insert("event_type".into(), json!(params.event_type));
        body.insert("trigger_type".into(), json!(params.trigger_type));
        insert_opt(&mut body, "trigger_metadata", params.trigger_metadata);
        body.insert("actions".into(), json!(params.actions));
        body.insert("enabled".into(), json!(params.enabled.unwrap_or(true)));
        insert_opt(&mut body, "exempt_roles", params.exempt_roles);
        insert_opt(&mut body, "exempt_channels", params.exempt_channels);

        let path = format!("/guilds/{}/auto-moderation/rules", params.guild_id);
        to_tool_result(
            self.client
                .post(&path, Some(&Value::Object(body)), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Modify an existing Auto Moderation rule in a guild. Requires MANAGE_GUILD.")]
    async fn modify_automod_rule(
        &self,
        Parameters(params): Parameters<ModifyAutoModRuleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.rule_id, "rule_id") {
            return err_result(e);
        }
        let mut body = Map::new();
        insert_opt(&mut body, "name", params.name);
        insert_opt(&mut body, "event_type", params.event_type);
        insert_opt(&mut body, "trigger_metadata", params.trigger_metadata);
        insert_opt(&mut body, "actions", params.actions);
        insert_opt(&mut body, "enabled", params.enabled);
        insert_opt(&mut body, "exempt_roles", params.exempt_roles);
        insert_opt(&mut body, "exempt_channels", params.exempt_channels);

        let path = format!(
            "/guilds/{}/auto-moderation/rules/{}",
            params.guild_id, params.rule_id
        );
        to_tool_result(
            self.client
                .patch(&path, &Value::Object(body), params.audit_log_reason.as_deref())
                .await,
        )
    }

    #[tool(description = "Delete an Auto Moderation rule from a guild. Requires MANAGE_GUILD.")]
    async fn delete_automod_rule(
        &self,
        Parameters(params): Parameters<DeleteAutoModRuleParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(e) = DiscordClient::validate_snowflake(&params.guild_id, "guild_id") {
            return err_result(e);
        }
        if let Err(e) = DiscordClient::validate_snowflake(&params.rule_id, "rule_id") {
            return err_result(e);
        }
        let path = format!(
            "/guilds/{}/auto-moderation/rules/{}",
            params.guild_id, params.rule_id
        );
        to_tool_result(
            self.client
                .delete(&path, params.audit_log_reason.as_deref())
                .await,
        )
    }
}
