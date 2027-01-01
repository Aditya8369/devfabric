use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Config;

/// Request payload sent to `/api/ai/explain`.
#[derive(Clone, Serialize, PartialEq, Eq)]
pub struct CodeQuery {
    pub code: String,
    pub query: String,
    pub context: String,
    pub language: String,
}

/// Response returned by `/api/ai/explain`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AIResponse {
    pub analysis: String,
    #[serde(default)]
    pub execution: String,
    #[serde(default)]
    pub suggestions: Vec<String>,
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

    /// Request a code explanation from `/api/ai/explain`.
    ///
    /// Neither the request source code nor any API credentials are logged.
    pub async fn explain_code(&self, payload: &CodeQuery) -> Result<AIResponse> {
        let url = format!("{}/api/ai/explain", self.config.api_url);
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
            let detail = extract_error_detail(&body)
                .unwrap_or_else(|| "Unexpected error response from DevFabric API".to_string());
            anyhow::bail!(
                "DevFabric API returned {} ({}): {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or("Error"),
                detail.trim()
            );
        }

        response
            .json::<AIResponse>()
            .await
            .context("Failed to parse explanation response from DevFabric API")
    }
}

fn extract_error_detail(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value.get("detail").and_then(|d| match d {
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    })
}
