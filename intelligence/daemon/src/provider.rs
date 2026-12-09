//! Provider abstraction. v1 ships a scripted provider for tests; the cloud
//! client (BYO key, provider-agnostic per O-1) plugs in behind the same trait.

use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderError(pub String);

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "provider error: {}", self.0)
    }
}

impl std::error::Error for ProviderError {}

pub trait Provider {
    fn respond(&mut self, prompt: &str) -> Result<String, ProviderError>;
}

#[derive(Default)]
pub struct ScriptedProvider {
    replies: VecDeque<String>,
    pub last_prompt: Option<String>,
}

impl ScriptedProvider {
    pub fn new(replies: &[&str]) -> Self {
        Self {
            replies: replies.iter().map(|r| r.to_string()).collect(),
            last_prompt: None,
        }
    }
}

impl Provider for ScriptedProvider {
    fn respond(&mut self, prompt: &str) -> Result<String, ProviderError> {
        self.last_prompt = Some(prompt.to_string());
        self.replies
            .pop_front()
            .ok_or_else(|| ProviderError("scripted replies exhausted".into()))
    }
}