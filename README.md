# Agent Voice

**A universal, local-first voice engine, MCP server, CLI, and desktop companion that lets AI coding agents speak.**

Agent Voice gives AI coding tools — including **Claude Code**, **OpenAI Codex CLI**, **Cursor**, **Windsurf**, **Gemini CLI**, **Antigravity**, **Ollama**, and shell workflows — a fast, 100% offline voice. When an agent finishes a long refactor, hits a failing test, or needs your confirmation, it speaks naturally aloud instead of waiting silently in a background terminal.

- **100% Offline & Private** — Zero API keys, zero accounts, zero telemetry, zero cloud servers, and zero outbound network requests.
- **Smart AI Speech Sanitizer** — Automatically strips fenced code blocks (```` ```rust ... ``` ````), Markdown syntax, ANSI terminal codes, and raw URLs so AI responses sound human instead of reading raw syntax aloud.
- **Sentence-by-Sentence Streaming** — Pipes directly from any AI CLI (`ollama ... | agent-voice stream`) and starts speaking from the very first completed sentence for low latency.
- **Native MCP Server (JSON-RPC 2.0 stdio)** — Exposes `speak`, `notify`, `list_voices`, `stop_speaking`, and `get_voice_status` to any MCP-compatible AI agent.
- **Multi-Backend Local TTS** — Works immediately offline via native OS voices (Windows WinRT/OneCore & SAPI, macOS AVSpeechSynthesizer, Linux speech-dispatcher) and supports optional local **Piper** neural `.onnx` voice models for studio-grade Turkish & English offline speech.
- **Bilingual & Cross-Platform** — Built with Rust, Tauri v2, React, TypeScript, and SQLite. Supports Dark & Light themes, English & Turkish (`EN` / `TR`), custom pronunciation rules, Quiet Hours, and System Tray controls.

---

## Screenshot

### Voice Studio & Live Smart Speech Sanitizer (Dark Theme)
![Agent Voice Studio Screenshot](docs/screenshots/studio-dark.png)

---

## Quick Start

### 1. Connect to AI Coding Agents (MCP)

#### Claude Code
```bash
claude mcp add agent-voice -- "C:\path\to\agent-voice.exe" mcp
```
Or add automatic completion hooks in `~/.claude/settings.json`:
```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "agent-voice notify --level success \"Claude finished its response\""
          }
        ]
      }
    ]
  }
}
```

#### Cursor / Windsurf / Antigravity / Gemini CLI (`mcp.json` / `mcp_config.json`)
```json
{
  "mcpServers": {
    "agent-voice": {
      "command": "agent-voice",
      "args": ["mcp"]
    }
  }
}
```

#### OpenAI Codex CLI (`~/.codex/config.toml`)
```toml
[mcp_servers.agent_voice]
command = "agent-voice"
args = ["mcp"]
```

### 2. Use Directly from the Command Line

```bash
# Speak a summary aloud (strips Markdown & code blocks automatically)
agent-voice speak "Build succeeded. All 14 tests passed."

# Stream any AI CLI output sentence-by-sentence in real time
ollama run llama3.2 "Summarize Rust lifetimes in 3 sentences" | agent-voice stream --tee

# Developer hook notification
cargo test --workspace && agent-voice notify --level success "All tests passed"

# List installed offline voices
agent-voice voices

# Generate copy-paste configs with your exact binary path
agent-voice config all
```

---

## Exposed MCP Tools

| Tool | Purpose |
| ---- | ------- |
| `speak` | Speaks text aloud with Markdown/code sanitization, priority (`low` / `normal` / `high` / `urgent`), optional `interrupt`, `voice`, `rate`, and `wait` |
| `notify` | Announces short developer status notifications (`info`, `success`, `warning`, `error`) |
| `list_voices` | Lists all available local OS and configured Piper neural voices |
| `stop_speaking` | Immediately halts active playback and optionally clears queued utterances |
| `get_voice_status` | Returns playback state (`idle`, `speaking`, `muted`, `quiet_hours`), active voice, and queue length |

---

## Optional Ultra-Natural Offline Neural Voices (Piper)

Agent Voice works out of the box using your OS voices (e.g., Windows OneCore voices such as `Microsoft Tolga` for Turkish or `Microsoft Zira` / `David` for English). For even more natural offline neural voices:

1. Download the open-source [Piper](https://github.com/rhasspy/piper) binary and an `.onnx` voice model (for example `tr_TR-fahrettin-medium.onnx` or `en_US-lessac-medium.onnx`).
2. Open **Agent Voice -> Filters & Settings -> Optional Local Piper Neural TTS** and enter the local paths to `piper` and your `.onnx` model.
3. Switch **TTS Backend** to **Local Piper Neural TTS**.

Everything stays 100% local and offline.

---

## Architecture

```
crates/
├── agent-voice-core/   # Multi-backend TTS queue, Markdown/code speech sanitizer,
│                       # sentence streamer, SQLite WAL history, JSON-RPC 2.0 MCP server
└── agent-voice-cli/    # Standalone `agent-voice` CLI + stdio MCP binary
src-tauri/              # Tauri v2 desktop companion, IPC bridge, native system tray
src/                    # React + TypeScript UI (Voice Studio, MCP & Hooks, History, Settings)
```

The CLI, MCP server, and Desktop app share the same local SQLite database (`agent_voice.db`), so every utterance spoken by an AI agent appears in the desktop Speech History with one-click Replay.

---

## Building from Source

### Prerequisites
- [Rust](https://rustup.rs/) (stable 1.78+)
- [Node.js](https://nodejs.org/) (20 LTS or 22+) and `npm`
- Tauri v2 OS prerequisites (Visual Studio Build Tools + WebView2 on Windows; Xcode CLT on macOS; `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `libspeechd-dev`, `clang`, `patchelf` on Linux)

### Commands
```bash
git clone https://github.com/Vladislaus35/agent-voice.git
cd agent-voice

npm install
cargo test --workspace
npm run typecheck && npm test

# Build standalone CLI + MCP binary
cargo build --release -p agent-voice-cli

# Build desktop app + native installer
npm run tauri build
```

---

## Companion Project

Pairs naturally with [**Agent Restore**](https://github.com/Vladislaus35/agent-restore) — a local-first checkpoint and recovery system for AI coding agents.

---

## License

Released under the [MIT License](LICENSE) — Copyright (c) 2026 **Vladislaus**.
See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for dependency licenses.
