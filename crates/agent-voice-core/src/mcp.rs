use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::time::Duration;

use crate::engine::VoiceEngine;
use crate::models::{SpeakRequest, SpeechPriority};

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Runs a standards-compliant JSON-RPC 2.0 stdio Model Context Protocol (MCP) server
/// so any AI coding agent (Claude Code, Cursor, Windsurf, Codex, Gemini, Antigravity)
/// can speak aloud, send voice notifications, list voices, or stop playback.
pub fn run_stdio_mcp_server(engine: Arc<VoiceEngine>) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(err) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {
                        "code": -32700,
                        "message": format!("Parse error: {}", err)
                    }
                });
                writeln!(out, "{}", err_resp)?;
                out.flush()?;
                continue;
            }
        };

        if let Some(resp) = handle_mcp_request(&engine, &req) {
            writeln!(out, "{}", resp)?;
            out.flush()?;
        }
    }

    // Drain any in-flight speech briefly before process exit
    engine.wait_until_idle(Duration::from_secs(15));
    Ok(())
}

/// Pure request handler (unit-testable without stdio).
pub fn handle_mcp_request(engine: &VoiceEngine, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let id = req.get("id").cloned();

    // JSON-RPC notifications have no `id` and expect no response
    let id_val = match id {
        Some(v) if !v.is_null() => v,
        _ => return None,
    };

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "agent-voice",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": mcp_tool_definitions()
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            dispatch_tool_call(engine, tool_name, &args)
        }
        other => Err((-32601, format!("Method not found: {}", other))),
    };

    Some(match result {
        Ok(res) => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": res
        }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": {
                "code": code,
                "message": message
            }
        }),
    })
}

pub fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "speak",
            "description": "Speak text aloud locally using Agent Voice. Automatically strips Markdown syntax, URLs, and fenced code blocks so spoken updates sound natural. Ideal for summarizing completed work or answering the user aloud.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {
                        "type": "string",
                        "description": "The text to speak aloud."
                    },
                    "priority": {
                        "type": "string",
                        "enum": ["low", "normal", "high", "urgent"],
                        "description": "Queue priority. 'urgent' interrupts current speech and overrides quiet hours."
                    },
                    "interrupt": {
                        "type": "boolean",
                        "description": "If true, stops current speech and speaks this immediately."
                    },
                    "voice": {
                        "type": "string",
                        "description": "Optional voice ID or name override."
                    },
                    "rate": {
                        "type": "number",
                        "description": "Optional speaking speed multiplier between 0.5 and 2.0 (default 1.0)."
                    },
                    "wait": {
                        "type": "boolean",
                        "description": "If true, waits until playback finishes before returning."
                    }
                },
                "required": ["text"]
            }
        },
        {
            "name": "notify",
            "description": "Speak a brief developer status notification (e.g., build finished, tests failed, user input needed).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "message": {
                        "type": "string",
                        "description": "Short notification message to announce aloud."
                    },
                    "level": {
                        "type": "string",
                        "enum": ["info", "success", "warning", "error"],
                        "description": "Severity level; 'error' uses high priority."
                    },
                    "title": {
                        "type": "string",
                        "description": "Optional short prefix label."
                    }
                },
                "required": ["message"]
            }
        },
        {
            "name": "list_voices",
            "description": "List all locally available offline OS and Piper neural TTS voices.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "stop_speaking",
            "description": "Immediately stop current speech playback and optionally clear the queue.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "clear_queue": {
                        "type": "boolean",
                        "description": "Whether to clear queued utterances too (default true)."
                    }
                }
            }
        },
        {
            "name": "get_voice_status",
            "description": "Return current Agent Voice playback state, active voice, mute status, and queue length.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }
    ])
}

fn dispatch_tool_call(
    engine: &VoiceEngine,
    tool_name: &str,
    args: &Value,
) -> Result<Value, (i32, String)> {
    match tool_name {
        "speak" => {
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if text.is_empty() {
                return Err((-32602, "Parameter 'text' must be a non-empty string".into()));
            }
            let priority = args
                .get("priority")
                .and_then(|v| v.as_str())
                .map(SpeechPriority::parse);
            let interrupt = args.get("interrupt").and_then(|v| v.as_bool());
            let voice_id = args
                .get("voice")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let rate = args.get("rate").and_then(|v| v.as_f64()).map(|n| n as f32);
            let wait = args.get("wait").and_then(|v| v.as_bool()).unwrap_or(false);

            let item = engine
                .speak(SpeakRequest {
                    text: text.to_string(),
                    source: Some("mcp".to_string()),
                    priority,
                    interrupt,
                    voice_id,
                    rate,
                    raw_mode: Some(false),
                })
                .map_err(|e| (-32000, e.to_string()))?;

            if wait {
                engine.wait_until_idle(Duration::from_secs(60));
            }

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": format!(
                        "Spoken status: {} ({} sentence(s)): {}",
                        item.status, item.sentence_count, item.spoken_text
                    )
                }]
            }))
        }
        "notify" => {
            let message = args
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if message.is_empty() {
                return Err((-32602, "Parameter 'message' is required".into()));
            }
            let level = args.get("level").and_then(|v| v.as_str()).unwrap_or("info");
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let composed = if title.is_empty() {
                message.to_string()
            } else {
                format!("{}. {}", title, message)
            };
            let priority = match level {
                "error" => SpeechPriority::High,
                "warning" => SpeechPriority::High,
                _ => SpeechPriority::Normal,
            };

            let item = engine
                .speak(SpeakRequest {
                    text: composed,
                    source: Some("mcp".to_string()),
                    priority: Some(priority),
                    interrupt: Some(level == "error"),
                    voice_id: None,
                    rate: None,
                    raw_mode: Some(false),
                })
                .map_err(|e| (-32000, e.to_string()))?;

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": format!("Notification queued ({}): {}", item.status, item.spoken_text)
                }]
            }))
        }
        "list_voices" => {
            let voices = engine.list_voices().map_err(|e| (-32000, e.to_string()))?;
            let pretty = serde_json::to_string_pretty(&voices).unwrap_or_default();
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": pretty
                }]
            }))
        }
        "stop_speaking" => {
            let clear = args
                .get("clear_queue")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            engine.stop(clear).map_err(|e| (-32000, e.to_string()))?;
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": "Playback stopped."
                }]
            }))
        }
        "get_voice_status" => {
            let status = engine.get_status().map_err(|e| (-32000, e.to_string()))?;
            let pretty = serde_json::to_string_pretty(&status).unwrap_or_default();
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": pretty
                }]
            }))
        }
        other => Err((-32602, format!("Unknown tool: {}", other))),
    }
}
