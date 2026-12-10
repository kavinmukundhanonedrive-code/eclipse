//! OpenAI-compatible chat-completions provider. Works with any endpoint that
//! speaks that shape (the model endpoint stays configurable, O-1).

use std::io::Read;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use super::{Provider, ProviderError};

pub const MAX_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct OpenAiCompatConfig {
    /// Full chat-completions URL, e.g. https://api.openai.com/v1/chat/completions
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub max_output_tokens: u32,
    pub timeout_ms: u64,
}

impl OpenAiCompatConfig {
    pub fn new(endpoint: impl Into<String>, model: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            model: model.into(),
            api_key: api_key.into(),
            max_output_tokens: 2048,
            timeout_ms: 60_000,
        }
    }
}

pub struct OpenAiCompatProvider {
    cfg: OpenAiCompatConfig,
    agent: ureq::Agent,
}

impl OpenAiCompatProvider {
    pub fn new(cfg: OpenAiCompatConfig) -> Self {
        let agent = ureq::builder()
            .timeout(Duration::from_millis(cfg.timeout_ms))
            .build();
        Self { cfg, agent }
    }
}

#[derive(Deserialize)]
struct ChatResponse {
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
}

impl Provider for OpenAiCompatProvider {
    fn respond(&mut self, prompt: &str) -> Result<String, ProviderError> {
        let body = json!({
            "model": self.cfg.model,
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0.2,
            "max_tokens": self.cfg.max_output_tokens,
            "response_format": {"type": "json_object"},
        });
        let response = self
            .agent
            .post(&self.cfg.endpoint)
            .set("Authorization", &format!("Bearer {}", self.cfg.api_key))
            .set("Content-Type", "application/json")
            .send_json(body);

        let response = match response {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let detail = read_capped(r.into_reader(), 200).unwrap_or_default();
                return Err(ProviderError(format!("HTTP {code}: {detail}")));
            }
            Err(e) => return Err(ProviderError(format!("transport: {e}"))),
        };

        let text = read_capped(response.into_reader(), MAX_RESPONSE_BYTES)?;
        let parsed: ChatResponse = serde_json::from_str(&text)
            .map_err(|e| ProviderError(format!("response is not chat JSON: {e}")))?;
        parsed
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ProviderError("response has no content".into()))
    }
}

fn read_capped(reader: impl Read, cap: usize) -> Result<String, ProviderError> {
    let mut buf = Vec::new();
    reader
        .take(cap as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| ProviderError(format!("read: {e}")))?;
    if buf.len() > cap {
        return Err(ProviderError(format!("response exceeds {cap} bytes")));
    }
    String::from_utf8(buf).map_err(|_| ProviderError("response is not UTF-8".into()))
}