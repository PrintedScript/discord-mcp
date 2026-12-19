use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::{Value, json};
use wiremock::matchers::{header, header_exists, method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use discord_mcp::client::DiscordClient;
use discord_mcp::error::DiscordError;
use discord_mcp::permissions::{decode_permissions, parse_permissions_spec};
use discord_mcp::server::DiscordMcpServer;

struct RetryOnceResponder {
    attempts: Arc<AtomicUsize>,
}

impl Respond for RetryOnceResponder {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        let n = self.attempts.fetch_add(1, Ordering::SeqCst);
        if n == 0 {
            ResponseTemplate::new(429).set_body_json(json!({
                "message": "You are being rate limited.",
                "retry_after": 0.05,
                "global": false
            }))
        } else {
            ResponseTemplate::new(200).set_body_json(json!({
                "id": "123456789012345678",
                "username": "TestBot"
            }))
        }
    }
}

#[test]
fn server_registers_all_discord_tools_without_duplicates() {
    let client = DiscordClient::new("test_token").unwrap();
    let server = DiscordMcpServer::new(client);
    let tools = server.tool_router.list_all();

    assert!(
        tools.len() >= 80,
        "Expected comprehensive Discord Bot API tool coverage (>=80 tools), found {}",
        tools.len()
    );

    let mut names = std::collections::HashSet::new();
    for t in &tools {
        assert!(
            names.insert(t.name.as_ref()),
            "Duplicate tool name detected: {}",
            t.name
        );
        assert!(
            t.description
                .as_ref()
                .is_some_and(|d| !d.trim().is_empty()),
            "Tool '{}' is missing a description",
            t.name
        );
    }

    // Spot-check key tools across all 12 domains
    for expected in [
        "get_bot_info",
        "get_discord_bot_capabilities",
        "modify_guild",
        "get_audit_log",
        "create_channel",
        "edit_channel_permission",
        "send_message",
        "bulk_delete_messages",
        "pin_or_unpin_message",
        "manage_reaction",
        "end_poll",
        "start_thread_without_message",
        "create_role",
        "modify_member",
        "ban_member",
        "bulk_ban_members",
        "create_automod_rule",
        "create_invite",
        "execute_webhook",
        "create_scheduled_event",
        "manage_stage_instance",
        "manage_guild_emoji",
        "manage_soundboard_sound",
        "manage_guild_template",
        "manage_application_command",
        "connect_gateway",
        "disconnect_gateway",
        "reconnect_gateway",
        "get_gateway_status",
        "subscribe_gateway_events",
        "unsubscribe_gateway_events",
        "list_gateway_subscriptions",
        "poll_gateway_events",
        "update_bot_presence",
        "request_guild_members",
        "get_message_formatting_guide",
        "get_attachment_and_cdn_guide",
        "get_components_guide",
        "get_gateway_events_guide",
        "respond_to_interaction",
        "manage_interaction_response",
        "manage_interaction_followup",
        "configure_interaction_auto_defer",
        "manage_webhook_message",
        "list_application_emojis",
        "manage_application_emoji",
        "manage_application_metadata",
        "manage_role_connection_metadata",
        "get_application_command_permissions",
        "get_gateway_bot_info",
        "update_voice_state",
    ] {
        assert!(
            names.contains(expected),
            "Expected tool '{expected}' not registered"
        );
    }
}

#[tokio::test]
async fn client_sends_bot_auth_and_url_encoded_audit_log_reason() {
    let mock = MockServer::start().await;

    Mock::given(method("DELETE"))
        .and(path("/guilds/111111111111111111/members/222222222222222222"))
        .and(header("authorization", "Bot super_secret_token"))
        .and(header("x-audit-log-reason", "Spam%20bot%20cleanup%21"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&mock)
        .await;

    let client = DiscordClient::with_base_url("Bot super_secret_token", mock.uri()).unwrap();
    let res = client
        .delete(
            "/guilds/111111111111111111/members/222222222222222222",
            Some("Spam bot cleanup!"),
        )
        .await
        .unwrap();

    assert_eq!(res["ok"], json!(true));
    assert_eq!(res["status"], json!(204));
}

#[tokio::test]
async fn client_retries_429_rate_limits_automatically() {
    let mock = MockServer::start().await;
    let attempts = Arc::new(AtomicUsize::new(0));

    Mock::given(method("GET"))
        .and(path("/users/@me"))
        .respond_with(RetryOnceResponder {
            attempts: attempts.clone(),
        })
        .expect(2)
        .mount(&mock)
        .await;

    let client = DiscordClient::with_base_url("test_token", mock.uri()).unwrap();
    let res = client.get("/users/@me", None).await.unwrap();

    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(res["username"], json!("TestBot"));
}

#[tokio::test]
async fn client_enriches_discord_permission_errors() {
    let mock = MockServer::start().await;

    Mock::given(method("PUT"))
        .and(path("/channels/111/messages/pins/222"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "code": 50013,
            "message": "Missing Permissions"
        })))
        .mount(&mock)
        .await;

    let client = DiscordClient::with_base_url("test_token", mock.uri()).unwrap();
    let err = client
        .put("/channels/111/messages/pins/222", None, None)
        .await
        .unwrap_err();

    match &err {
        DiscordError::Api {
            status,
            code,
            hint,
            ..
        } => {
            assert_eq!(*status, 403);
            assert_eq!(*code, Some(50013));
            let h = hint.as_deref().unwrap();
            assert!(h.contains("PIN_MESSAGES"));
            assert!(h.contains("role hierarchy"));
        }
        other => panic!("Unexpected error variant: {other:?}"),
    }

    let formatted: Value = serde_json::from_str(&err.to_agent_message()).unwrap();
    assert_eq!(formatted["discord_code"], json!(50013));
}

#[tokio::test]
async fn unauthenticated_webhook_request_does_not_leak_bot_token() {
    let mock = MockServer::start().await;

    // Must NOT contain Authorization header
    Mock::given(method("POST"))
        .and(path("/webhooks/123456789012345678/webhook_secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "999" })))
        .expect(1)
        .mount(&mock)
        .await;

    Mock::given(header_exists("authorization"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&mock)
        .await;

    let client = DiscordClient::with_base_url("bot_secret", mock.uri()).unwrap();
    let body = json!({ "content": "Hello via webhook" });
    let res = client
        .request_unauthenticated(
            reqwest::Method::POST,
            "/webhooks/123456789012345678/webhook_secret",
            None,
            Some(&body),
        )
        .await
        .unwrap();

    assert_eq!(res["id"], json!("999"));
}

#[test]
fn permission_bitfield_helpers_support_pin_messages_and_names() {
    let raw = parse_permissions_spec("MANAGE_CHANNELS, MANAGE_ROLES, PIN_MESSAGES").unwrap();
    let bits: u64 = raw.parse().unwrap();
    let decoded = decode_permissions(bits);
    assert!(decoded.contains(&"MANAGE_CHANNELS"));
    assert!(decoded.contains(&"MANAGE_ROLES"));
    assert!(decoded.contains(&"PIN_MESSAGES"));
    assert_eq!(bits & (1 << 51), 1 << 51);
}

#[tokio::test]
async fn stdio_mcp_handshake_lists_tools_and_executes_tool_calls() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::process::Command;

    let mock = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/channels/111111111111111111/messages"))
        .and(header("authorization", "Bot mcp_e2e_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "999999999999999999",
            "channel_id": "111111111111111111",
            "content": "Hello from MCP!"
        })))
        .expect(1)
        .mount(&mock)
        .await;

    let bin = env!("CARGO_BIN_EXE_discord-mcp");
    let mut child = Command::new(bin)
        .env("DISCORD_BOT_TOKEN", "mcp_e2e_token")
        .env("DISCORD_API_BASE", mock.uri())
        .env("RUST_LOG", "warn")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn discord-mcp binary");

    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout).lines();

    // 1. Initialize handshake
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-03-26",
            "capabilities": {},
            "clientInfo": { "name": "test-client", "version": "0.1.0" }
        }
    });
    stdin
        .write_all(format!("{init_req}\n").as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();

    let init_line = reader.next_line().await.unwrap().expect("Expected initialize response");
    let init_resp: Value = serde_json::from_str(&init_line).unwrap();
    assert_eq!(init_resp["id"], json!(1));
    assert_eq!(init_resp["result"]["serverInfo"]["name"], json!("discord-mcp"));

    // 2. Initialized notification
    let initialized = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    stdin
        .write_all(format!("{initialized}\n").as_bytes())
        .await
        .unwrap();

    // 3. List tools
    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    });
    stdin
        .write_all(format!("{list_req}\n").as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();

    let list_line = reader.next_line().await.unwrap().expect("Expected tools/list response");
    let list_resp: Value = serde_json::from_str(&list_line).unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert!(tools.len() >= 80, "Expected >=80 tools, got {}", tools.len());

    // 4. Call local capabilities encoder tool
    let cap_req = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "get_discord_bot_capabilities",
            "arguments": {
                "encode_permissions": ["VIEW_CHANNEL", "SEND_MESSAGES", "PIN_MESSAGES"]
            }
        }
    });
    stdin
        .write_all(format!("{cap_req}\n").as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();

    let cap_line = reader.next_line().await.unwrap().expect("Expected capabilities response");
    let cap_resp: Value = serde_json::from_str(&cap_line).unwrap();
    assert_eq!(cap_resp["result"]["isError"], json!(false));
    let cap_text = cap_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(cap_text.contains("PIN_MESSAGES"));

    // 5. Call send_message against wiremock Discord API
    let send_req = json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "send_message",
            "arguments": {
                "channel_id": "111111111111111111",
                "content": "Hello from MCP!"
            }
        }
    });
    stdin
        .write_all(format!("{send_req}\n").as_bytes())
        .await
        .unwrap();
    stdin.flush().await.unwrap();

    let send_line = reader.next_line().await.unwrap().expect("Expected send_message response");
    let send_resp: Value = serde_json::from_str(&send_line).unwrap();
    assert_eq!(send_resp["result"]["isError"], json!(false));
    let send_text = send_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(send_text.contains("999999999999999999"));

    drop(stdin);
    let _ = child.wait().await;
}

#[tokio::test]
async fn gateway_handles_identify_dispatch_op7_reconnect_and_op6_resume() {
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;

    use discord_mcp::gateway::{GatewayConnectionState, GatewayManager};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let ws_url = format!("ws://{addr}/?v=10&encoding=json");
    let resume_url = format!("ws://{addr}");

    // Mock Discord Gateway server handling Conn 1 (Identify -> Ready -> Dispatch -> Op 7 Reconnect)
    // and Conn 2 (Resume -> missed Dispatch -> RESUMED)
    let server_task = tokio::spawn(async move {
        // --- Connection 1 ---
        let (stream1, _) = listener.accept().await.unwrap();
        let mut ws1 = accept_async(stream1).await.unwrap();

        // Send Op 10 Hello
        ws1.send(Message::Text(
            json!({ "op": 10, "d": { "heartbeat_interval": 2000 } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

        // Expect Op 2 Identify
        let identify_txt = loop {
            match ws1.next().await.unwrap().unwrap() {
                Message::Text(t) => {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    if v["op"] == 1 {
                        // Heartbeat ACK
                        ws1.send(Message::Text(json!({ "op": 11 }).to_string().into()))
                            .await
                            .unwrap();
                        continue;
                    }
                    break v;
                }
                _ => continue,
            }
        };
        assert_eq!(identify_txt["op"], json!(2));
        assert_eq!(identify_txt["d"]["token"], json!("gw_test_token"));

        // Send READY (s=1)
        ws1.send(Message::Text(
            json!({
                "op": 0,
                "s": 1,
                "t": "READY",
                "d": {
                    "session_id": "sess_resume_42",
                    "resume_gateway_url": resume_url,
                    "user": { "id": "999", "username": "MockBot" },
                    "guilds": [{ "id": "111" }]
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        // Send MESSAGE_CREATE (s=2)
        ws1.send(Message::Text(
            json!({
                "op": 0,
                "s": 2,
                "t": "MESSAGE_CREATE",
                "d": {
                    "id": "m1",
                    "guild_id": "111",
                    "channel_id": "222",
                    "content": "before reconnect"
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        // Give client a moment to observe READY + MESSAGE_CREATE, then issue Op 7 Reconnect
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        ws1.send(Message::Text(json!({ "op": 7, "d": null }).to_string().into()))
            .await
            .unwrap();

        // --- Connection 2 (Resume) ---
        let (stream2, _) = listener.accept().await.unwrap();
        let mut ws2 = accept_async(stream2).await.unwrap();

        ws2.send(Message::Text(
            json!({ "op": 10, "d": { "heartbeat_interval": 2000 } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

        // Expect Op 6 Resume with session_id="sess_resume_42" and seq=2
        let resume_txt = loop {
            match ws2.next().await.unwrap().unwrap() {
                Message::Text(t) => {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    if v["op"] == 1 {
                        ws2.send(Message::Text(json!({ "op": 11 }).to_string().into()))
                            .await
                            .unwrap();
                        continue;
                    }
                    break v;
                }
                _ => continue,
            }
        };
        assert_eq!(resume_txt["op"], json!(6));
        assert_eq!(resume_txt["d"]["session_id"], json!("sess_resume_42"));
        assert_eq!(resume_txt["d"]["seq"], json!(2));

        // Send replayed MESSAGE_CREATE (s=3) + RESUMED (s=4)
        ws2.send(Message::Text(
            json!({
                "op": 0,
                "s": 3,
                "t": "MESSAGE_CREATE",
                "d": {
                    "id": "m2",
                    "guild_id": "111",
                    "channel_id": "222",
                    "content": "after op7 resume"
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        ws2.send(Message::Text(
            json!({ "op": 0, "s": 4, "t": "RESUMED", "d": {} })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();

        // Keep connection open briefly until client disconnects
        let _ = tokio::time::timeout(std::time::Duration::from_secs(3), ws2.next()).await;
    });

    let client = DiscordClient::new("gw_test_token").unwrap();
    let gw = GatewayManager::new(client);

    // Subscribe to MESSAGE_CREATE in guild 111 + GATEWAY_RECONNECT lifecycle event
    gw.subscribe(
        Some("msg-sub".into()),
        Some(vec!["MESSAGE_CREATE".into()]),
        Some("111".into()),
        Some("222".into()),
        Some(50),
    )
    .await;
    gw.subscribe(
        Some("lifecycle-sub".into()),
        Some(vec!["GATEWAY_RECONNECT".into(), "RESUMED".into()]),
        None,
        None,
        Some(50),
    )
    .await;

    let snap = gw
        .connect(1 | (1 << 9), None, Some(ws_url), 5)
        .await
        .unwrap();
    assert_eq!(snap.state, GatewayConnectionState::Connected);
    assert_eq!(snap.session_id.as_deref(), Some("sess_resume_42"));

    // Wait for both MESSAGE_CREATE events (one pre-reconnect, one post-Op7-resume)
    let mut collected = Vec::new();
    for _ in 0..5 {
        let (evs, _, _) = gw
            .poll_events(Some("msg-sub"), None, 10, true, 3)
            .await
            .unwrap();
        collected.extend(evs);
        if collected.len() >= 2 {
            break;
        }
    }
    assert_eq!(collected.len(), 2);
    assert_eq!(collected[0].data["content"], json!("before reconnect"));
    assert_eq!(collected[1].data["content"], json!("after op7 resume"));

    // Verify lifecycle events & counters recorded the Op 7 Reconnect + Op 6 Resume
    let (lifecycle, _, _) = gw
        .poll_events(Some("lifecycle-sub"), None, 10, true, 3)
        .await
        .unwrap();
    let ltypes: Vec<&str> = lifecycle.iter().map(|e| e.event_type.as_str()).collect();
    assert!(ltypes.contains(&"GATEWAY_RECONNECT"));
    assert!(ltypes.contains(&"RESUMED"));

    let final_snap = gw.status().await;
    assert!(final_snap.reconnect_count >= 1);
    assert!(final_snap.resume_count >= 1);
    assert_eq!(final_snap.last_sequence, Some(4));

    gw.disconnect().await;
    server_task.await.unwrap();
}

#[tokio::test]
async fn gateway_fails_cleanly_on_fatal_close_code_4014() {
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::protocol::CloseFrame;
    use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

    use discord_mcp::gateway::GatewayManager;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let ws_url = format!("ws://{addr}/?v=10&encoding=json");

    let server_task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(stream).await.unwrap();
        ws.send(Message::Text(
            json!({ "op": 10, "d": { "heartbeat_interval": 2000 } })
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let _ = ws.next().await; // Identify
        ws.send(Message::Close(Some(CloseFrame {
            code: CloseCode::Library(4014),
            reason: "Disallowed intent(s).".into(),
        })))
        .await
        .unwrap();
    });

    let client = DiscordClient::new("gw_test_token").unwrap();
    let gw = GatewayManager::new(client);
    let err = gw
        .connect(1 << 15, None, Some(ws_url), 5)
        .await
        .unwrap_err();

    match err {
        DiscordError::Api { code, hint, .. } => {
            assert_eq!(code, Some(4014));
            assert!(hint.unwrap().contains("privileged intent"));
        }
        other => panic!("Expected Api(4014), got {other:?}"),
    }

    server_task.await.unwrap();
}

#[tokio::test]
async fn multipart_file_upload_sends_payload_json_and_files_parts() {
    use discord_mcp::tools::{FileAttachmentInput, build_discord_multipart};
    use wiremock::matchers::body_string_contains;

    let mock = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/channels/111111111111111111/messages"))
        .and(header("authorization", "Bot upload_token"))
        .and(body_string_contains("name=\"payload_json\""))
        .and(body_string_contains("name=\"files[0]\""))
        .and(body_string_contains("SPOILER_secret.txt"))
        .and(body_string_contains("hello discord multipart"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "888888888888888888",
            "attachments": [{ "id": "777", "filename": "SPOILER_secret.txt" }]
        })))
        .expect(1)
        .mount(&mock)
        .await;

    let mut payload = serde_json::Map::new();
    payload.insert("content".into(), json!("See attached"));
    let form = build_discord_multipart(
        payload,
        vec![FileAttachmentInput {
            filename: "secret.txt".into(),
            file_path: None,
            content_base64: None,
            content_text: Some("hello discord multipart".into()),
            content_type: None,
            description: Some("Sensitive notes".into()),
            spoiler: Some(true),
        }],
        None,
    )
    .await
    .unwrap();

    let client = DiscordClient::with_base_url("upload_token", mock.uri()).unwrap();
    let res = client
        .request_multipart(
            reqwest::Method::POST,
            "/channels/111111111111111111/messages",
            None,
            form,
            None,
            true,
        )
        .await
        .unwrap();
    assert_eq!(res["attachments"][0]["filename"], json!("SPOILER_secret.txt"));
}

#[tokio::test]
async fn interaction_tools_callback_original_followup_and_gateway_auto_defer() {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;
    use tokio::process::Command;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;
    use wiremock::matchers::{body_json, body_string_contains, query_param};

    use discord_mcp::gateway::{GatewayManager, InteractionAutoDeferConfig};

    let mock = MockServer::start().await;

    // 1. Mock callback with ?with_response=true and multipart file upload (data.attachments)
    Mock::given(method("POST"))
        .and(path("/interactions/900000000000000001/tok_cb_1/callback"))
        .and(query_param("with_response", "true"))
        .and(body_string_contains("name=\"payload_json\""))
        .and(body_string_contains("name=\"files[0]\""))
        .and(body_string_contains("reply.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "interaction": { "id": "900000000000000001", "type": 2 },
            "resource": { "type": 4, "message": { "id": "900000000000000010" } }
        })))
        .expect(1)
        .mount(&mock)
        .await;

    // 2. Mock @original edit & followup create
    Mock::given(method("PATCH"))
        .and(path("/webhooks/555555555555555555/tok_cb_1/messages/@original"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "900000000000000010",
            "content": "Updated original response"
        })))
        .expect(1)
        .mount(&mock)
        .await;

    Mock::given(method("POST"))
        .and(path("/webhooks/555555555555555555/tok_cb_1"))
        .and(query_param("wait", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "900000000000000011",
            "content": "Ephemeral followup"
        })))
        .expect(1)
        .mount(&mock)
        .await;

    // Exercise MCP stdio tools end-to-end
    let bin = env!("CARGO_BIN_EXE_discord-mcp");
    let mut child = Command::new(bin)
        .env("DISCORD_BOT_TOKEN", "interaction_test_token")
        .env("DISCORD_API_BASE", mock.uri())
        .env("RUST_LOG", "warn")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn discord-mcp");

    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap()).lines();

    async fn send_line(stdin: &mut tokio::process::ChildStdin, val: Value) {
        stdin
            .write_all(format!("{val}\n").as_bytes())
            .await
            .unwrap();
        stdin.flush().await.unwrap();
    }

    send_line(
        &mut stdin,
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "0.1" } }
        }),
    )
    .await;
    let _ = reader.next_line().await.unwrap().unwrap();
    send_line(&mut stdin, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;

    // Call respond_to_interaction with multipart file + with_response=true
    send_line(
        &mut stdin,
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "respond_to_interaction",
                "arguments": {
                    "interaction_id": "900000000000000001",
                    "interaction_token": "tok_cb_1",
                    "callback_type": 4,
                    "with_response": true,
                    "content": "Here is your file!",
                    "flags": 64,
                    "files": [{ "filename": "reply.txt", "content_text": "interaction attachment" }]
                }
            }
        }),
    )
    .await;
    let resp2: Value = serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(resp2["result"]["isError"], json!(false));

    // Call manage_interaction_response (edit @original)
    send_line(
        &mut stdin,
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {
                "name": "manage_interaction_response",
                "arguments": {
                    "action": "edit",
                    "application_id": "555555555555555555",
                    "interaction_token": "tok_cb_1",
                    "content": "Updated original response"
                }
            }
        }),
    )
    .await;
    let resp3: Value = serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(resp3["result"]["isError"], json!(false));

    // Call manage_interaction_followup (create ephemeral)
    send_line(
        &mut stdin,
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": {
                "name": "manage_interaction_followup",
                "arguments": {
                    "action": "create",
                    "application_id": "555555555555555555",
                    "interaction_token": "tok_cb_1",
                    "content": "Ephemeral followup",
                    "flags": 64
                }
            }
        }),
    )
    .await;
    let resp4: Value = serde_json::from_str(&reader.next_line().await.unwrap().unwrap()).unwrap();
    assert_eq!(resp4["result"]["isError"], json!(false));

    drop(stdin);
    let _ = child.wait().await;

    // 3. Test Gateway auto-defer on incoming INTERACTION_CREATE
    Mock::given(method("POST"))
        .and(path("/interactions/900000000000000099/tok_auto_99/callback"))
        .and(body_json(json!({ "type": 5, "data": { "flags": 64 } })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&mock)
        .await;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let ws_url = format!("ws://{addr}/?v=10&encoding=json");

    let ws_task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(stream).await.unwrap();
        ws.send(Message::Text(
            json!({ "op": 10, "d": { "heartbeat_interval": 5000 } }).to_string().into(),
        ))
        .await
        .unwrap();
        let _ = ws.next().await; // Identify
        ws.send(Message::Text(
            json!({
                "op": 0, "s": 1, "t": "READY",
                "d": { "session_id": "s_int", "resume_gateway_url": format!("ws://{addr}"), "user": { "id": "1" }, "guilds": [] }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        ws.send(Message::Text(
            json!({
                "op": 0, "s": 2, "t": "INTERACTION_CREATE",
                "d": {
                    "id": "900000000000000099",
                    "type": 2,
                    "token": "tok_auto_99",
                    "guild_id": "111",
                    "channel_id": "222",
                    "data": { "name": "ask" }
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), ws.next()).await;
    });

    let client = DiscordClient::with_base_url("interaction_test_token", mock.uri()).unwrap();
    let gw = GatewayManager::new(client);
    gw.set_auto_defer_config(InteractionAutoDeferConfig {
        enabled: true,
        ephemeral: true,
        component_mode: "update".into(),
        skip_command_names: vec![],
        skip_custom_id_prefixes: vec![],
    })
    .await;
    gw.subscribe(
        Some("int-sub".into()),
        Some(vec!["INTERACTION_CREATE".into()]),
        None,
        None,
        Some(20),
    )
    .await;
    gw.connect(1, None, Some(ws_url), 5).await.unwrap();

    let (evs, _, _) = gw.poll_events(Some("int-sub"), None, 5, true, 3).await.unwrap();
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].data["_mcp_auto_deferred"], json!(true));
    assert_eq!(evs[0].data["_mcp_auto_defer_callback_type"], json!(5));

    // Give spawned background auto-defer HTTP POST a moment to hit wiremock
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    gw.disconnect().await;
    ws_task.await.unwrap();
}
