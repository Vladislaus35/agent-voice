use crate::models::IntegrationSnippet;

/// Generates ready-to-copy MCP and hook configurations for popular AI coding tools.
pub fn generate_integration_snippets(cli_binary_path: &str) -> Vec<IntegrationSnippet> {
    let bin = if cli_binary_path.trim().is_empty() {
        "agent-voice"
    } else {
        cli_binary_path.trim()
    };
    let escaped_json_bin = bin.replace('\\', "\\\\");

    vec![
        IntegrationSnippet {
            id: "claude_code".into(),
            name: "Claude Code (MCP + Stop Hook)".into(),
            file_hint: "Terminal / ~/.claude/settings.json".into(),
            language: "json".into(),
            description: "Registers Agent Voice as an MCP server AND speaks automatically when Claude finishes a task or asks for permission.".into(),
            snippet: format!(
r#"// 1) Add MCP server in terminal:
// claude mcp add agent-voice -- "{bin}" mcp

// 2) Optional automatic voice notifications in ~/.claude/settings.json:
{{
  "hooks": {{
    "Stop": [
      {{
        "hooks": [
          {{
            "type": "command",
            "command": "\"{escaped_json_bin}\" notify --level success \"Claude finished its response\""
          }}
        ]
      }}
    ],
    "Notification": [
      {{
        "hooks": [
          {{
            "type": "command",
            "command": "\"{escaped_json_bin}\" notify --level warning \"Claude needs your attention\""
          }}
        ]
      }}
    ]
  }}
}}"#
            ),
        },
        IntegrationSnippet {
            id: "cursor".into(),
            name: "Cursor IDE (MCP)".into(),
            file_hint: ".cursor/mcp.json".into(),
            language: "json".into(),
            description: "Enables Cursor Composer & Agent to call speak, notify, and list_voices tools directly.".into(),
            snippet: format!(
r#"{{
  "mcpServers": {{
    "agent-voice": {{
      "command": "{escaped_json_bin}",
      "args": ["mcp"]
    }}
  }}
}}"#
            ),
        },
        IntegrationSnippet {
            id: "windsurf".into(),
            name: "Windsurf / Antigravity / Gemini CLI (MCP)".into(),
            file_hint: "mcp_config.json".into(),
            language: "json".into(),
            description: "Works with Windsurf Cascade, Antigravity, and Gemini CLI over standard stdio MCP.".into(),
            snippet: format!(
r#"{{
  "mcpServers": {{
    "agent-voice": {{
      "command": "{escaped_json_bin}",
      "args": ["mcp"]
    }}
  }}
}}"#
            ),
        },
        IntegrationSnippet {
            id: "codex".into(),
            name: "OpenAI Codex CLI (MCP)".into(),
            file_hint: "~/.codex/config.toml".into(),
            language: "toml".into(),
            description: "Adds Agent Voice as a local stdio MCP server for Codex CLI sessions.".into(),
            snippet: format!(
r#"[mcp_servers.agent_voice]
command = "{escaped_json_bin}"
args = ["mcp"]"#
            ),
        },
        IntegrationSnippet {
            id: "shell".into(),
            name: "Shell Piping & Streaming CLI".into(),
            file_hint: "PowerShell / Bash / Zsh".into(),
            language: "bash".into(),
            description: "Pipe any AI CLI, Ollama output, or long build command straight into sentence-streaming speech.".into(),
            snippet: format!(
r#"# Speak a single message (automatically strips Markdown & code blocks)
"{bin}" speak "Build succeeded. All 24 tests passed."

# Stream piped AI output sentence-by-sentence in real time
ollama run llama3.2 "Explain Rust ownership in 3 sentences" | "{bin}" stream

# Announce when a long build finishes
cargo test --workspace && "{bin}" notify --level success "All tests passed""#
            ),
        },
    ]
}
