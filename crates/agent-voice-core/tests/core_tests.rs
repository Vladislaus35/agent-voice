use agent_voice_core::{
    generate_integration_snippets, handle_mcp_request, sanitize_for_speech, split_into_sentences,
    SpeakRequest, SpeechPriority, StreamingSentenceBuffer, VoiceEngine, VoiceSettings,
};
use serde_json::json;
use tempfile::TempDir;

#[test]
fn sanitizer_strips_code_blocks_urls_markdown_and_applies_pronunciations() {
    let settings = VoiceSettings::default();
    let ai_reply = r#"
## Build Complete

**All 12 tests passed** in `src/engine.rs`! Check [the report](https://example.com/ci/123) or https://logs.internal/run/42.

```rust
fn main() {
    println!("Should not be read aloud");
}
```

MCP and SQLite are ready for CLI usage.
"#;

    let preview = sanitize_for_speech(ai_reply, &settings);
    assert_eq!(preview.code_blocks_stripped, 1);
    assert_eq!(preview.urls_stripped, 1);
    assert!(!preview.spoken_text.contains("println!"));
    assert!(!preview.spoken_text.contains("https://"));
    assert!(preview.spoken_text.contains("the report"));
    assert!(preview.spoken_text.contains("rust code snippet omitted"));
    assert!(preview.spoken_text.contains("M C P"));
    assert!(preview.spoken_text.contains("sequel lite"));
    assert!(preview.spoken_text.contains("C L I"));
    assert!(preview.sentences.len() >= 3);
}

#[test]
fn sanitizer_supports_turkish_announcements() {
    let mut settings = VoiceSettings::default();
    settings.language = "tr".into();

    let raw = "Kod güncellendi.\n```ts\nconst x = 1;\n```\nDetaylar https://example.com adresinde.";
    let preview = sanitize_for_speech(raw, &settings);
    assert!(preview.spoken_text.contains("ts kod bloğu atlandı"));
    assert!(preview.spoken_text.contains("bağlantı"));
}

#[test]
fn sentence_splitter_preserves_versions_and_filenames() {
    let text = "Updated Agent Voice v1.0.0 in src/main.rs. Everything works! Ready now?";
    let sentences = split_into_sentences(text);
    assert_eq!(sentences.len(), 3);
    assert_eq!(sentences[0], "Updated Agent Voice v1.0.0 in src/main.rs.");
    assert_eq!(sentences[1], "Everything works!");
    assert_eq!(sentences[2], "Ready now?");
}

#[test]
fn streaming_sentence_buffer_emits_immediately() {
    let mut buf = StreamingSentenceBuffer::new();
    assert!(buf.push_chunk("Build started on ").is_empty());
    let s1 = buf.push_chunk("Windows. Now running ");
    assert_eq!(s1, vec!["Build started on Windows."]);
    let s2 = buf.push_chunk("unit tests! Finalizing");
    assert_eq!(s2, vec!["Now running unit tests!"]);
    assert_eq!(buf.flush(), Some("Finalizing".to_string()));
}

#[test]
fn mcp_protocol_tools_and_history_persistence() {
    let dir = TempDir::new().unwrap();
    let engine = VoiceEngine::open(Some(dir.path().to_path_buf())).unwrap();
    // Mute during automated test so CI/dev machine stays silent while still recording history
    engine.set_muted(true).unwrap();

    // 1. initialize
    let init_resp = handle_mcp_request(
        &engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }),
    )
    .unwrap();
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "agent-voice");

    // 2. tools/list
    let list_resp = handle_mcp_request(
        &engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        }),
    )
    .unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5);

    // 3. tools/call -> speak
    let speak_resp = handle_mcp_request(
        &engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "speak",
                "arguments": {
                    "text": "Deployment finished cleanly.",
                    "priority": "normal"
                }
            }
        }),
    )
    .unwrap();
    assert!(speak_resp["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Deployment finished cleanly."));

    // 4. tools/call -> notify
    let notify_resp = handle_mcp_request(
        &engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "notify",
                "arguments": {
                    "title": "Tests",
                    "message": "All 12 passed",
                    "level": "success"
                }
            }
        }),
    )
    .unwrap();
    assert!(notify_resp["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Tests. All 12 passed"));

    // 5. History persisted in SQLite & searchable
    let history = engine.list_history(Some("Deployment"), Some("mcp"), 20).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].status, "muted");
    assert_eq!(history[0].source, "mcp");

    // 6. Unknown method returns JSON-RPC error -32601
    let err_resp = handle_mcp_request(
        &engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "nonexistent/method"
        }),
    )
    .unwrap();
    assert_eq!(err_resp["error"]["code"], -32601);

    // 7. Direct speak API with max_spoken_chars truncation
    let mut s = engine.get_settings().unwrap();
    s.max_spoken_chars = 120;
    engine.save_settings(s).unwrap();
    let long_item = engine
        .speak(SpeakRequest {
            text: "word ".repeat(60),
            source: Some("cli".into()),
            priority: Some(SpeechPriority::Low),
            interrupt: Some(false),
            voice_id: None,
            rate: None,
            raw_mode: Some(false),
        })
        .unwrap();
    assert!(long_item.spoken_text.chars().count() <= 125);

    engine.shutdown();
}

#[test]
fn integration_snippets_cover_all_major_agents() {
    let snippets = generate_integration_snippets("C:\\Tools\\agent-voice.exe");
    let ids: Vec<&str> = snippets.iter().map(|s| s.id.as_str()).collect();
    assert!(ids.contains(&"claude_code"));
    assert!(ids.contains(&"cursor"));
    assert!(ids.contains(&"windsurf"));
    assert!(ids.contains(&"codex"));
    assert!(ids.contains(&"shell"));
    assert!(snippets[1].snippet.contains("C:\\\\Tools\\\\agent-voice.exe"));
}
