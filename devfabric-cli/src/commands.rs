use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::ai_client::{AiClient, CodeQuery, DebugResponse};

/// Output format for CLI commands that support structured output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
}

/// Source of code or error input for `devfabric debug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebugInput {
    Inline(String),
    File(PathBuf),
    Stdin,
}

/// Parsed options for `devfabric debug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugOptions {
    pub input: DebugInput,
    pub language: Option<String>,
    pub query: String,
    pub context: String,
    pub format: OutputFormat,
}

pub fn init() -> Result<()> {
    println!("Initializing DevFabric...");
    Ok(())
}

pub fn ai_command(prompt: &str) -> Result<()> {
    println!("Sending AI query: {}", prompt);
    Ok(())
}

pub fn generate_tests() -> Result<()> {
    println!("Generating test cases...");
    Ok(())
}

pub fn deploy() -> Result<()> {
    println!("Deploying locally...");
    Ok(())
}

/// Run DevFabric's debugging analysis and print either human-readable text or JSON.
pub async fn debug_command(options: DebugOptions, client: &AiClient) -> Result<()> {
    let (code, inferred_language) = resolve_debug_input(&options.input)?;
    if code.trim().is_empty() {
        bail!("Source code or error input must not be empty.");
    }

    let language = options
        .language
        .as_deref()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .unwrap_or(inferred_language);

    let payload = CodeQuery {
        code,
        query: options.query,
        context: options.context,
        language,
    };

    let response = client.debug_code(&payload).await?;
    let rendered = render_debug_output(&response, options.format)?;
    println!("{}", rendered);
    Ok(())
}

/// Render a `DebugResponse` in the requested output format.
pub fn render_debug_output(response: &DebugResponse, format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Json => format_debug_json(response),
        OutputFormat::Text => Ok(format_debug_text(response)),
    }
}

/// Serialize a `DebugResponse` as pretty-printed JSON for script consumption.
pub fn format_debug_json(response: &DebugResponse) -> Result<String> {
    serde_json::to_string_pretty(response).context("Failed to serialize debug response as JSON")
}

/// Format a `DebugResponse` as human-readable terminal output.
pub fn format_debug_text(response: &DebugResponse) -> String {
    if response.count == 0 && response.details.is_empty() && response.issues.is_empty() {
        return "No debugging issues found.".to_string();
    }

    let mut lines = Vec::new();
    lines.push(format!("Found {} debugging issue(s):", response.count));

    if !response.details.is_empty() {
        for item in &response.details {
            let severity = item.severity.to_uppercase();
            let location = match item.line {
                Some(line) => format!(" (Line {})", line),
                None => String::new(),
            };
            lines.push(format!("  [{}]{} {}", severity, location, item.message));
            if !item.suggestion.trim().is_empty() {
                lines.push(format!("    Suggestion: {}", item.suggestion));
            }
        }
    } else {
        for issue in &response.issues {
            lines.push(format!("  - {}", issue));
        }
    }

    lines.join("\n")
}

fn resolve_debug_input(input: &DebugInput) -> Result<(String, String)> {
    match input {
        DebugInput::Inline(text) => Ok((text.clone(), "python".to_string())),
        DebugInput::File(path) => {
            let content = fs::read_to_string(path)
                .with_context(|| format!("Failed to read file: {}", path.display()))?;
            let language = infer_language_from_path(path).to_string();
            Ok((content, language))
        }
        DebugInput::Stdin => {
            let mut buffer = String::new();
            io::stdin()
                .read_to_string(&mut buffer)
                .context("Failed to read source code from stdin")?;
            Ok((buffer, "python".to_string()))
        }
    }
}

/// Infer the DevFabric language identifier from a file extension.
pub fn infer_language_from_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("js") | Some("mjs") | Some("cjs") => "javascript",
        Some("ts") | Some("tsx") => "typescript",
        _ => "python",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ai_client::DebugIssue;

    #[test]
    fn format_debug_json_preserves_structured_fields() {
        let response = DebugResponse {
            issues: vec!["[ERROR] (Line 1) SyntaxError: invalid syntax".to_string()],
            details: vec![DebugIssue {
                severity: "error".to_string(),
                message: "SyntaxError: invalid syntax".to_string(),
                line: Some(1),
                suggestion: "Check parentheses and colons.".to_string(),
            }],
            count: 1,
            metadata: json!({
                "provider": "local-analyzer",
                "language": "python"
            }),
        };

        let rendered = render_debug_output(&response, OutputFormat::Json).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&rendered).unwrap();

        assert_eq!(parsed["count"], 1);
        assert_eq!(parsed["details"][0]["severity"], "error");
        assert_eq!(parsed["details"][0]["line"], 1);
        assert_eq!(parsed["details"][0]["message"], "SyntaxError: invalid syntax");
        assert_eq!(parsed["details"][0]["suggestion"], "Check parentheses and colons.");
        assert_eq!(parsed["metadata"]["provider"], "local-analyzer");
    }

    #[test]
    fn format_debug_text_renders_details_and_empty_state() {
        let empty = DebugResponse {
            issues: vec![],
            details: vec![],
            count: 0,
            metadata: json!({}),
        };
        assert_eq!(
            render_debug_output(&empty, OutputFormat::Text).unwrap(),
            "No debugging issues found."
        );

        let populated = DebugResponse {
            issues: vec![],
            details: vec![DebugIssue {
                severity: "warning".to_string(),
                message: "Use of eval()".to_string(),
                line: Some(3),
                suggestion: "Avoid eval() on untrusted input.".to_string(),
            }],
            count: 1,
            metadata: json!({}),
        };
        let text = render_debug_output(&populated, OutputFormat::Text).unwrap();
        assert!(text.contains("Found 1 debugging issue(s):"));
        assert!(text.contains("[WARNING] (Line 3) Use of eval()"));
        assert!(text.contains("Suggestion: Avoid eval() on untrusted input."));
    }

    #[test]
    fn infer_language_handles_supported_extensions() {
        assert_eq!(infer_language_from_path(Path::new("app.py")), "python");
        assert_eq!(infer_language_from_path(Path::new("index.js")), "javascript");
        assert_eq!(infer_language_from_path(Path::new("main.ts")), "typescript");
        assert_eq!(infer_language_from_path(Path::new("component.tsx")), "typescript");
        assert_eq!(infer_language_from_path(Path::new("unknown.txt")), "python");
    }
}
