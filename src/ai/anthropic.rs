use std::pin::Pin;

use anyhow::{anyhow, bail, Context, Result};
use futures::Stream;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::{Deserialize, Serialize};

use crate::ai::sse::SseBuffer;
use crate::ai::{http_client, require_env, ApiError, ProviderRequest, StreamEvent};

const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";

#[derive(Debug, Clone)]
pub struct AnthropicClient {
    api_key: String,
}

impl AnthropicClient {
    pub fn new() -> Result<Self> {
        let api_key = require_env("ANTHROPIC_API_KEY")?;
        Ok(Self { api_key })
    }

    pub fn stream_request(
        &self,
        request: &ProviderRequest,
    ) -> Pin<Box<dyn Stream<Item = Result<StreamEvent>> + Send + '_>> {
        let api_key = self.api_key.clone();
        let anthropic_request = AnthropicMessageRequest::from_request(request);

        Box::pin(async_stream::try_stream! {
            let mut headers = HeaderMap::new();
            headers.insert("x-api-key", HeaderValue::from_str(&api_key)?);
            headers.insert("anthropic-version", HeaderValue::from_static(ANTHROPIC_VERSION));
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

            let http = http_client()?;

            let response = http
                .post(ANTHROPIC_URL)
                .headers(headers)
                .json(&anthropic_request)
                .send()
                .await
                .context("Failed to send Anthropic request")?;

            if !response.status().is_success() {
                let status = response.status();
                let body = response.text().await.unwrap_or_default();
                Err(anyhow!("Anthropic request failed with status {}: {}", status, body.trim()))?;
                return;
            }

            yield StreamEvent::Start;

            let mut buffer = SseBuffer::default();
            let mut stream = response.bytes_stream();

            use futures::StreamExt;
            while let Some(chunk) = stream.next().await {
                buffer.push(&chunk.context("Failed to read chunk")?);
                while let Some(data) = buffer.next_data() {
                    match parse_event(&data)? {
                        Some(StreamEvent::Done) => {
                            yield StreamEvent::Done;
                            return;
                        }
                        Some(event) => yield event,
                        None => {}
                    }
                }
            }

            yield StreamEvent::Done;
        })
    }
}

/// Interpret one `data:` payload; `None` for events with nothing to show.
fn parse_event(data: &str) -> Result<Option<StreamEvent>> {
    let Ok(event) = serde_json::from_str::<AnthropicStreamEvent>(data) else {
        return Ok(None);
    };
    Ok(match event.event_type.as_str() {
        "content_block_delta" => event
            .delta
            .and_then(|delta| delta.text)
            .filter(|text| !text.is_empty())
            .map(StreamEvent::Delta),
        "message_stop" => Some(StreamEvent::Done),
        // Failures after the 200 response (e.g. overload) arrive as an event.
        "error" => bail!(
            "Anthropic stream failed: {}",
            event.error.unwrap_or_default().message
        ),
        _ => None,
    })
}

#[derive(Debug, Serialize)]
struct AnthropicMessageRequest {
    model: String,
    max_tokens: u32,
    messages: Vec<AnthropicMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    stream: bool,
}

impl AnthropicMessageRequest {
    fn from_request(request: &ProviderRequest) -> Self {
        let messages = request
            .messages
            .iter()
            .map(|message| AnthropicMessage {
                role: message.role.clone(),
                content: message.content.clone(),
            })
            .collect();

        Self {
            model: request.model.clone(),
            max_tokens: request.max_tokens.unwrap_or(256),
            messages,
            system: request.system.clone(),
            stream: true,
        }
    }
}

#[derive(Debug, Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct AnthropicStreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    delta: Option<AnthropicDelta>,
    error: Option<ApiError>,
}

#[derive(Debug, Deserialize)]
struct AnthropicDelta {
    text: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stream_events() {
        let delta =
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#;
        assert!(matches!(parse_event(delta), Ok(Some(StreamEvent::Delta(t))) if t == "Hi"));
        assert!(matches!(
            parse_event(r#"{"type":"message_stop"}"#),
            Ok(Some(StreamEvent::Done))
        ));
        assert!(matches!(parse_event(r#"{"type":"ping"}"#), Ok(None)));
        let error =
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        assert_eq!(
            parse_event(error).unwrap_err().to_string(),
            "Anthropic stream failed: Overloaded"
        );
    }
}
