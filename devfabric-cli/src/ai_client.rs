use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Config;

/// Request payload sent to `/api/ai/debug`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CodeQuery {
    pub code: String,
    pub query: String,
    pub context: String,
    pub language: String,
}

/// Individual structured finding returned by DevFabric's debugging endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DebugIssue {
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub line: Option<usize>,
    #[serde(default)]
    pub suggestion: String,
}

/// Full structured response returned by `/api/ai/debug`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugResponse {
    #[serde(default)]
    pub issues: Vec<String>,
    #[serde(default)]
    pub details: Vec<DebugIssue>,
    pub count: usize,
    #[serde(default)]
    pub metadata: Value,
}

/// HTTP client for communicating with the DevFabric backend API.
#[derive(Debug, Clone)]
pub struct AiClient {
    http: Client,
    config: Config,
}

impl AiClient {
    /// Create a new client from the given configuration.
    pub fn new(config: Config) -> Self {
        Self {
            http: Client::new(),
            config,
        }
    }

    /// Send a debugging analysis request to `/api/ai/debug`.
    pub async fn debug_code(&self, payload: &CodeQuery) -> Result<DebugResponse> {
        let url = format!("{}/api/ai/debug", self.config.api_url);
        let mut request = self.http.post(&url).json(payload);

        if let Some(api_key) = &self.config.api_key {
            request = request.bearer_auth(api_key);
        }

        let response = request
            .send()
            .await
            .with_context(|| format!("Failed to reach DevFabric API at {}", url))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let detail = extract_error_detail(&body).unwrap_or(body);
            anyhow::bail!("DevFabric API returned {} ({}): {}", status.as_u16(), status.canonical_reason().unwrap_or("Error"), detail.trim());
        }

        response
            .json::<DebugResponse>()
            .await
            .context("Failed to parse structured debug response from DevFabric API")
    }
}

fn extract_error_detail(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value
        .get("detail")
        .and_then(|d| match d {
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        })
}
