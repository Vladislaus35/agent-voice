use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VoiceError {
    #[error("TTS engine unavailable: {0}")]
    EngineUnavailable(String),

    #[error("Voice not found: {0}")]
    VoiceNotFound(String),

    #[error("Piper backend error: {0}")]
    PiperError(String),

    #[error("Speech synthesis failed: {0}")]
    SynthesisFailed(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Internal lock poisoned")]
    LockPoisoned,
}

#[derive(Debug, Clone, Serialize)]
pub struct StructuredError {
    pub code: &'static str,
    pub message: String,
}

impl VoiceError {
    pub fn code(&self) -> &'static str {
        match self {
            VoiceError::EngineUnavailable(_) => "ENGINE_UNAVAILABLE",
            VoiceError::VoiceNotFound(_) => "VOICE_NOT_FOUND",
            VoiceError::PiperError(_) => "PIPER_ERROR",
            VoiceError::SynthesisFailed(_) => "SYNTHESIS_FAILED",
            VoiceError::InvalidConfig(_) => "INVALID_CONFIG",
            VoiceError::Database(_) => "DATABASE_ERROR",
            VoiceError::Io(_) => "IO_ERROR",
            VoiceError::Serde(_) => "SERIALIZATION_ERROR",
            VoiceError::LockPoisoned => "LOCK_POISONED",
        }
    }

    pub fn to_structured(&self) -> StructuredError {
        StructuredError {
            code: self.code(),
            message: self.to_string(),
        }
    }
}

pub type VoiceResult<T> = Result<T, VoiceError>;
