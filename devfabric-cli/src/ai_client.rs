use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::Config;

/// Request payload sent to `/api/ai/generate-tests`.
#[derive(Clone, Serialize, PartialEq, Eq)]
pub struct TestGenerationRequest {
    pub language: String,
    pub code: String,
    pub framework: String,
}

/// Response returned by `/api/ai/generate-tests`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestGenerationResponse {
    #[serde(default)]
    pub tests: Vec<String>,
    pub count: usize,
    pub language: String,
    pub framework: String,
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

    /// Request unit test generation from `/api/ai/generate-tests`.
    pub async fn generate_tests(
        &self,
        payload: &TestGenerationRequest,
    ) -> Result<TestGenerationResponse> {
        let url = format!("{}/api/ai/generate-tests", self.config.api_url);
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
            .json::<TestGenerationResponse>()
            .await
            .context("Failed to parse test generation response from DevFabric API")
    }
}

fn extract_error_detail(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value.get("detail").and_then(|d| match d {
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    })
}
