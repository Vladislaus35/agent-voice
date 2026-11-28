pub mod config_gen;
pub mod db;
pub mod engine;
pub mod error;
pub mod mcp;
pub mod models;
pub mod sanitizer;

pub use config_gen::generate_integration_snippets;
pub use db::default_data_dir;
pub use engine::VoiceEngine;
pub use error::{StructuredError, VoiceError, VoiceResult};
pub use mcp::{handle_mcp_request, mcp_tool_definitions, run_stdio_mcp_server};
pub use models::*;
pub use sanitizer::{sanitize_for_speech, split_into_sentences, StreamingSentenceBuffer};
