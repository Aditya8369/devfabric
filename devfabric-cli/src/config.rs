use std::env;

/// Runtime configuration for the DevFabric CLI.
#[derive(Debug, Clone)]
pub struct Config {
    pub api_url: String,
    pub api_key: Option<String>,
}

impl Config {
    /// Load configuration from environment variables with sensible defaults.
    pub fn from_env() -> Self {
        Self {
            api_url: get_api_url(),
            api_key: get_api_key(),
        }
    }
}

/// Return the configured DevFabric API base URL without a trailing slash.
pub fn get_api_url() -> String {
    env::var("DEVFABRIC_API_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8000".to_string())
        .trim_end_matches('/')
        .to_string()
}

/// Return the optional DevFabric API key from `DEVFABRIC_API_KEY`.
pub fn get_api_key() -> Option<String> {
    env::var("DEVFABRIC_API_KEY")
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}
