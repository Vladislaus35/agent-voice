# Changelog

## [1.0.0] - 2026-11-28

### Added
- **Core Voice Engine (`agent-voice-core`)**:
  - Multi-backend offline TTS supporting Native OS TTS (Windows WinRT/SAPI, macOS AVSpeechSynthesizer, Linux speech-dispatcher) and optional local Piper neural `.onnx` models.
  - Smart AI Speech Sanitizer stripping fenced code blocks, Markdown formatting, ANSI escape sequences, and URLs with custom pronunciation rules and low-latency sentence chunking.
  - Prioritized speech queue with `low`, `normal`, `high`, and `urgent` (interrupting) levels, mute toggle, and configurable Quiet Hours.
  - Shared local SQLite (WAL) settings and searchable speech history store.
  - Full JSON-RPC 2.0 stdio MCP server (`speak`, `notify`, `list_voices`, `stop_speaking`, `get_voice_status`).
- **Standalone CLI (`agent-voice`)**:
  - `speak`, `stream` (real-time sentence streaming from piped AI output), `notify`, `voices`, `mcp`, `config`, `history`, and `status` commands.
- **Desktop Companion App (Tauri v2 + React + TypeScript)**:
  - Live Voice Studio & Sanitizer preview, one-click MCP & Hook integration snippets (Claude Code, Cursor, Windsurf, Codex, Antigravity, Shell), searchable Speech History with Replay, Pronunciation Dictionary editor, System Tray integration, Dark & Light themes, and English & Turkish (`EN`/`TR`) localization.
