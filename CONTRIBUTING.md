# Contributing to Agent Voice

Thank you for contributing to **Agent Voice**!

## Core Principles

1. **100% Local-First & Offline**: Zero API keys, zero accounts, zero telemetry, zero outbound network requests.
2. **Developer-Ergonomic Speech**: AI replies contain Markdown, stack traces, URLs, and code blocks — speech sanitization must stay clean, predictable, and fast.
3. **Provider-Independent**: Works with any AI coding tool via standard JSON-RPC 2.0 MCP (`agent-voice mcp`) or Unix/Windows CLI piping (`agent-voice stream`).
4. **License Compatibility**: Only use permissive, MIT-compatible dependencies and document them in `THIRD_PARTY_NOTICES.md`.

## Development Commands

```bash
npm install
cargo test --workspace
npm run typecheck && npm test
npm run tauri dev
npm run tauri build
cargo build --release -p agent-voice-cli
```

If you modify UI strings, please update both English (`en`) and Turkish (`tr`) in `src/i18n/translations.ts`.
