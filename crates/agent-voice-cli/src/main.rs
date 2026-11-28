use agent_voice_core::{
    generate_integration_snippets, run_stdio_mcp_server, SpeakRequest, SpeechPriority,
    StreamingSentenceBuffer, VoiceEngine,
};
use clap::{Parser, Subcommand};
use std::io::{self, BufRead, Read};
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "agent-voice",
    version,
    about = "Local-first voice engine & MCP server that lets AI coding agents speak."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Speak text aloud (automatically sanitizes Markdown and code blocks).
    Speak {
        /// Text to speak (omit when using --stdin).
        text: Option<String>,
        /// Read text from stdin.
        #[arg(long)]
        stdin: bool,
        /// Priority: low, normal, high, urgent.
        #[arg(long, default_value = "normal")]
        priority: String,
        /// Interrupt any currently playing utterance.
        #[arg(long)]
        interrupt: bool,
        /// Optional voice ID or name override.
        #[arg(long)]
        voice: Option<String>,
        /// Optional speed multiplier (0.5 - 2.0).
        #[arg(long)]
        rate: Option<f32>,
        /// Disable Markdown/code sanitization and read verbatim.
        #[arg(long)]
        raw: bool,
        /// Return immediately without waiting for playback to finish.
        #[arg(long)]
        no_wait: bool,
    },

    /// Stream piped AI output from stdin and begin speaking sentence-by-sentence in real time.
    Stream {
        /// Optional voice ID or name override.
        #[arg(long)]
        voice: Option<String>,
        /// Optional speed multiplier (0.5 - 2.0).
        #[arg(long)]
        rate: Option<f32>,
        /// Echo incoming stdin back to stdout so pipelines keep working transparently.
        #[arg(long)]
        tee: bool,
    },

    /// Announce a short developer notification (ideal for Claude Code / shell hooks).
    Notify {
        /// Notification message.
        message: String,
        /// Level: info, success, warning, error.
        #[arg(long, default_value = "info")]
        level: String,
        /// Optional short prefix title.
        #[arg(long)]
        title: Option<String>,
    },

    /// List locally available offline OS and Piper neural voices.
    Voices {
        /// Output JSON format.
        #[arg(long)]
        json: bool,
    },

    /// Run the JSON-RPC 2.0 stdio Model Context Protocol (MCP) server for AI agents.
    Mcp,

    /// Print ready-to-paste MCP / Hook configuration snippets.
    Config {
        /// Filter target: claude_code, cursor, windsurf, codex, shell, or all.
        #[arg(default_value = "all")]
        target: String,
    },

    /// Show recent spoken agent utterances from the local SQLite log.
    History {
        #[arg(long, default_value_t = 15)]
        limit: u32,
    },

    /// Show current Agent Voice engine status.
    Status,
}

fn main() {
    let cli = Cli::parse();
    let engine = match VoiceEngine::open(None) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("agent-voice error: {}", err);
            std::process::exit(1);
        }
    };

    let code = match cli.command {
        Commands::Speak {
            text,
            stdin,
            priority,
            interrupt,
            voice,
            rate,
            raw,
            no_wait,
        } => {
            let content = if stdin || text.is_none() {
                let mut buf = String::new();
                if let Err(e) = io::stdin().read_to_string(&mut buf) {
                    eprintln!("Failed to read stdin: {}", e);
                    std::process::exit(1);
                }
                buf
            } else {
                text.unwrap_or_default()
            };

            if content.trim().is_empty() {
                0
            } else {
                match engine.speak(SpeakRequest {
                    text: content,
                    source: Some("cli".into()),
                    priority: Some(SpeechPriority::parse(&priority)),
                    interrupt: Some(interrupt),
                    voice_id: voice,
                    rate,
                    raw_mode: Some(raw),
                }) {
                    Ok(item) => {
                        if !no_wait && item.status != "muted" {
                            engine.wait_until_idle(Duration::from_secs(120));
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("Speak failed: {}", e);
                        1
                    }
                }
            }
        }

        Commands::Stream { voice, rate, tee } => {
            let mut splitter = StreamingSentenceBuffer::new();
            let stdin = io::stdin();
            let mut line = String::new();
            let mut reader = stdin.lock();

            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if tee {
                            print!("{}", line);
                        }
                        for sentence in splitter.push_chunk(&line) {
                            let _ = engine.speak(SpeakRequest {
                                text: sentence,
                                source: Some("cli".into()),
                                priority: Some(SpeechPriority::Normal),
                                interrupt: Some(false),
                                voice_id: voice.clone(),
                                rate,
                                raw_mode: Some(false),
                            });
                        }
                    }
                    Err(e) => {
                        eprintln!("Stream read error: {}", e);
                        break;
                    }
                }
            }
            if let Some(tail) = splitter.flush() {
                let _ = engine.speak(SpeakRequest {
                    text: tail,
                    source: Some("cli".into()),
                    priority: Some(SpeechPriority::Normal),
                    interrupt: Some(false),
                    voice_id: voice,
                    rate,
                    raw_mode: Some(false),
                });
            }
            engine.wait_until_idle(Duration::from_secs(120));
            0
        }

        Commands::Notify {
            message,
            level,
            title,
        } => {
            let composed = match title {
                Some(t) if !t.trim().is_empty() => format!("{}. {}", t.trim(), message),
                _ => message,
            };
            let priority = match level.as_str() {
                "error" | "warning" => SpeechPriority::High,
                _ => SpeechPriority::Normal,
            };
            match engine.speak(SpeakRequest {
                text: composed,
                source: Some("hook".into()),
                priority: Some(priority),
                interrupt: Some(level == "error"),
                voice_id: None,
                rate: None,
                raw_mode: Some(false),
            }) {
                Ok(item) => {
                    if item.status != "muted" {
                        engine.wait_until_idle(Duration::from_secs(45));
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Notify failed: {}", e);
                    1
                }
            }
        }

        Commands::Voices { json } => match engine.list_voices() {
            Ok(voices) => {
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&voices).unwrap_or_default()
                    );
                } else {
                    for v in voices {
                        println!(
                            "{} | {} | {} | id={}",
                            v.name, v.language, v.backend, v.id
                        );
                    }
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to list voices: {}", e);
                1
            }
        },

        Commands::Mcp => match run_stdio_mcp_server(engine.clone()) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("MCP server error: {}", e);
                1
            }
        },

        Commands::Config { target } => {
            let exe_path = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| "agent-voice".to_string());
            let snippets = generate_integration_snippets(&exe_path);
            for s in snippets {
                if target == "all" || s.id.eq_ignore_ascii_case(&target) {
                    println!("=== {} ({}) ===", s.name, s.file_hint);
                    println!("{}\n", s.snippet);
                }
            }
            0
        }

        Commands::History { limit } => match engine.list_history(None, None, limit) {
            Ok(items) => {
                for it in items {
                    println!(
                        "[{}] ({}/{}) {}",
                        it.created_at, it.source, it.status, it.spoken_text
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to read history: {}", e);
                1
            }
        },

        Commands::Status => match engine.get_status() {
            Ok(st) => {
                println!("{}", serde_json::to_string_pretty(&st).unwrap_or_default());
                0
            }
            Err(e) => {
                eprintln!("Status error: {}", e);
                1
            }
        },
    };

    engine.shutdown();
    std::process::exit(code);
}
