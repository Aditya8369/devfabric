use std::env;
use std::fmt;

/// Runtime configuration for the DevFabric CLI.
#[derive(Clone)]
pub struct Config {
    pub api_url: String,
    pub api_key: Option<String>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("api_url", &self.api_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

impl Config {
    /// Load configuration from environment variables without embedding credentials.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_debug_redacts_api_key() {
        let cfg = Config {
            api_url: "http://127.0.0.1:8000".to_string(),
            api_key: Some("secret-token-value".to_string()),
        };
        let formatted = format!("{:?}", cfg);
        assert!(!formatted.contains("secret-token-value"));
        assert!(formatted.contains("[REDACTED]"));
    }
}
