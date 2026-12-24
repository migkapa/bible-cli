mod anthropic;
mod openai;
mod sse;

use std::pin::Pin;
use std::time::Duration;

use anyhow::{bail, Result};
use futures::Stream;
use serde::Deserialize;

pub use anthropic::AnthropicClient;
pub use openai::OpenAiClient;

#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub model: String,
    pub system: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Start,
    Delta(String),
    Done,
}

pub enum AiProvider {
    OpenAi(OpenAiClient),
    Anthropic(AnthropicClient),
}

impl AiProvider {
    /// The provider used when `--provider` is not given: OpenAI, unless
    /// Anthropic's is the only key available.
    pub fn default_name(has_openai_key: bool, has_anthropic_key: bool) -> &'static str {
        if has_anthropic_key && !has_openai_key {
            "anthropic"
        } else {
            "openai"
        }
    }

    /// The model used when `--model` is not given. Each provider needs its own:
    /// one model name for both meant Anthropic was always sent an OpenAI model.
    pub fn default_model(name: &str) -> Option<&'static str> {
        match name.to_lowercase().as_str() {
            "openai" => Some("gpt-4o-mini"),
            "anthropic" => Some("claude-haiku-4-5-20251001"),
            _ => None,
        }
    }

    pub fn from_name(name: &str) -> Result<Self> {
        match name.to_lowercase().as_str() {
            "openai" => Ok(Self::OpenAi(OpenAiClient::new()?)),
            "anthropic" => Ok(Self::Anthropic(AnthropicClient::new()?)),
            _ => bail!("Unknown provider: {}", name),
        }
    }

    pub fn stream_request(
        &self,
        request: &ProviderRequest,
    ) -> Pin<Box<dyn Stream<Item = Result<StreamEvent>> + Send + '_>> {
        match self {
            Self::OpenAi(client) => client.stream_request(request),
            Self::Anthropic(client) => client.stream_request(request),
        }
    }
}

/// An environment variable's value, treating an empty one as unset.
pub fn env_value(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

pub fn require_env(key: &str) -> Result<String> {
    match env_value(key) {
        Some(value) => Ok(value),
        None => bail!("Missing required environment variable: {}", key),
    }
}

/// An HTTP client for streaming. The limit is on silence, not total time: an
/// overall timeout would cut off a long answer that is still arriving.
fn http_client() -> reqwest::Result<reqwest::Client> {
    const TIMEOUT: Duration = Duration::from_secs(60);
    reqwest::Client::builder()
        .connect_timeout(TIMEOUT)
        .read_timeout(TIMEOUT)
        .build()
}

/// The error object both providers may send in the middle of a stream.
#[derive(Debug, Default, Deserialize)]
struct ApiError {
    #[serde(default)]
    message: String,
}
