use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PronunciationRule {
    pub pattern: String,
    pub replacement: String,
    pub case_sensitive: bool,
}

pub fn default_pronunciation_rules() -> Vec<PronunciationRule> {
    vec![
        PronunciationRule {
            pattern: "MCP".into(),
            replacement: "M C P".into(),
            case_sensitive: true,
        },
        PronunciationRule {
            pattern: "CLI".into(),
            replacement: "C L I".into(),
            case_sensitive: true,
        },
        PronunciationRule {
            pattern: "API".into(),
            replacement: "A P I".into(),
            case_sensitive: true,
        },
        PronunciationRule {
            pattern: "SQLite".into(),
            replacement: "sequel lite".into(),
            case_sensitive: false,
        },
        PronunciationRule {
            pattern: "npm".into(),
            replacement: "N P M".into(),
            case_sensitive: true,
        },
        PronunciationRule {
            pattern: "PR".into(),
            replacement: "pull request".into(),
            case_sensitive: true,
        },
        PronunciationRule {
            pattern: "CI/CD".into(),
            replacement: "C I C D".into(),
            case_sensitive: false,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSettings {
    pub language: String,             // "en" | "tr"
    pub theme: String,                // "dark" | "light"
    pub backend: String,              // "native" | "piper"
    pub voice_id: Option<String>,     // Selected OS voice ID or name
    pub rate: f32,                    // 0.5 .. 2.0 (1.0 = normal)
    pub pitch: f32,                   // 0.5 .. 2.0 (1.0 = normal)
    pub volume: f32,                  // 0.0 .. 1.0
    pub muted: bool,
    pub strip_code_blocks: bool,
    pub announce_code_blocks: bool,
    pub strip_urls: bool,
    pub max_spoken_chars: usize,
    pub stream_sentences: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_hours_start: String,    // "23:00"
    pub quiet_hours_end: String,      // "08:00"
    pub minimize_to_tray: bool,
    pub piper_binary_path: String,
    pub piper_model_path: String,
    pub pronunciation_rules: Vec<PronunciationRule>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            language: "en".to_string(),
            theme: "dark".to_string(),
            backend: "native".to_string(),
            voice_id: None,
            rate: 1.0,
            pitch: 1.0,
            volume: 0.9,
            muted: false,
            strip_code_blocks: true,
            announce_code_blocks: true,
            strip_urls: true,
            max_spoken_chars: 1600,
            stream_sentences: true,
            quiet_hours_enabled: false,
            quiet_hours_start: "23:00".to_string(),
            quiet_hours_end: "08:00".to_string(),
            minimize_to_tray: true,
            piper_binary_path: String::new(),
            piper_model_path: String::new(),
            pronunciation_rules: default_pronunciation_rules(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub language: String,
    pub backend: String, // "native" | "piper"
    pub gender: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechPriority {
    Low,
    Normal,
    High,
    Urgent,
}

impl SpeechPriority {
    pub fn as_str(&self) -> &'static str {
        match self {
            SpeechPriority::Low => "low",
            SpeechPriority::Normal => "normal",
            SpeechPriority::High => "high",
            SpeechPriority::Urgent => "urgent",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "low" => SpeechPriority::Low,
            "high" => SpeechPriority::High,
            "urgent" => SpeechPriority::Urgent,
            _ => SpeechPriority::Normal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeakRequest {
    pub text: String,
    pub source: Option<String>, // "mcp" | "cli" | "desktop" | "hook"
    pub priority: Option<SpeechPriority>,
    pub interrupt: Option<bool>,
    pub voice_id: Option<String>,
    pub rate: Option<f32>,
    pub raw_mode: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SanitizePreview {
    pub spoken_text: String,
    pub sentences: Vec<String>,
    pub code_blocks_stripped: usize,
    pub urls_stripped: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechHistoryItem {
    pub id: String,
    pub source: String,
    pub priority: SpeechPriority,
    pub raw_text: String,
    pub spoken_text: String,
    pub voice_name: String,
    pub backend: String,
    pub status: String, // "queued" | "speaking" | "completed" | "muted" | "interrupted" | "error"
    pub sentence_count: usize,
    pub duration_ms: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub state: String, // "idle" | "speaking" | "muted" | "quiet_hours" | "error"
    pub active_item_id: Option<String>,
    pub active_sentence: Option<String>,
    pub queue_length: usize,
    pub muted: bool,
    pub in_quiet_hours: bool,
    pub backend: String,
    pub active_voice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceEvent {
    pub kind: String, // "status" | "history_added" | "sentence" | "error"
    pub status: EngineStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationSnippet {
    pub id: String,
    pub name: String,
    pub file_hint: String,
    pub language: String, // "json" | "toml" | "bash"
    pub snippet: String,
    pub description: String,
}
