# Security Policy

## Privacy & Security Architecture

- **Strictly offline**: Agent Voice performs no outbound network requests and enforces a strict Content Security Policy (CSP) blocking external origins.
- **Local storage only**: Speech history and preferences are stored locally in SQLite (`agent_voice.db`) on your machine.
- **No shell injection**: Native TTS runs directly through OS speech APIs (`WinRT`/`SAPI`, `AVSpeechSynthesizer`, `speech-dispatcher`), and optional Piper neural TTS passes arguments directly via `Command::args` without shell interpolation.

## Reporting a Vulnerability

Please report security issues privately through GitHub's **Security -> Report a vulnerability** workflow rather than opening a public issue.
