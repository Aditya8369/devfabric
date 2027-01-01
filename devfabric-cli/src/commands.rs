use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::ai_client::{AIResponse, AiClient, CodeQuery};

/// Output format for `devfabric explain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
}

/// Source of code input for `devfabric explain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplainInput {
    Inline(String),
    File(PathBuf),
    Stdin,
}

/// Parsed options for `devfabric explain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainOptions {
    pub input: ExplainInput,
    pub language: Option<String>,
    pub query: String,
    pub context: String,
    pub format: OutputFormat,
}

pub fn init() -> Result<()> {
    println!("Initializing DevFabric...");
    Ok(())
}

/// Send an explanation request for inline code/query via `/api/ai/explain` without logging input.
pub async fn ai_command(prompt: &str, client: &AiClient) -> Result<()> {
    if prompt.trim().is_empty() {
        bail!("Input must not be empty.");
    }
    let payload = CodeQuery {
        code: prompt.to_string(),
        query: "explain".to_string(),
        context: String::new(),
        language: "python".to_string(),
    };
    let response = client.explain_code(&payload).await?;
    println!("{}", format_explain_text(&response));
    Ok(())
}

/// Request a code explanation from the DevFabric backend and print the result.
pub async fn explain_command(options: ExplainOptions, client: &AiClient) -> Result<()> {
    let (code, inferred_language) = resolve_explain_input(&options.input)?;
    if code.trim().is_empty() {
        bail!("Source code must not be empty.");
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

    let response = client.explain_code(&payload).await?;
    let rendered = render_explain_output(&response, options.format)?;
    println!("{}", rendered);
    Ok(())
}

pub fn generate_tests() -> Result<()> {
    println!("Generating test cases...");
    Ok(())
}

pub fn debug_command(error: &str) -> Result<()> {
    println!("Debugging: {}", error);
    Ok(())
}

pub fn deploy() -> Result<()> {
    println!("Deploying locally...");
    Ok(())
}

/// Render an `AIResponse` in the requested output format.
pub fn render_explain_output(response: &AIResponse, format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Json => {
            serde_json::to_string_pretty(response).context("Failed to serialize explanation as JSON")
        }
        OutputFormat::Text => Ok(format_explain_text(response)),
    }
}

/// Format an `AIResponse` for terminal display.
pub fn format_explain_text(response: &AIResponse) -> String {
    let mut sections = Vec::new();

    if !response.analysis.trim().is_empty() {
        sections.push(response.analysis.trim().to_string());
    }

    if !response.suggestions.is_empty() {
        let mut suggestion_lines = vec!["Suggestions:".to_string()];
        for suggestion in &response.suggestions {
            suggestion_lines.push(format!("  - {}", suggestion));
        }
        sections.push(suggestion_lines.join("\n"));
    }

    if sections.is_empty() {
        "No explanation returned by the DevFabric backend.".to_string()
    } else {
        sections.join("\n\n")
    }
}

fn resolve_explain_input(input: &ExplainInput) -> Result<(String, String)> {
    match input {
        ExplainInput::Inline(text) => Ok((text.clone(), "python".to_string())),
        ExplainInput::File(path) => {
            let content = fs::read_to_string(path)
                .with_context(|| format!("Failed to read file: {}", path.display()))?;
            let language = infer_language_from_path(path).to_string();
            Ok((content, language))
        }
        ExplainInput::Stdin => {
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

    #[test]
    fn format_explain_text_includes_analysis_and_suggestions() {
        let response = AIResponse {
            analysis: "Defines `add(a, b)` which returns the sum.".to_string(),
            execution: String::new(),
            suggestions: vec![
                "Add type hints.".to_string(),
                "Add a docstring.".to_string(),
            ],
            metadata: json!({"provider": "local-analyzer"}),
        };

        let text = render_explain_output(&response, OutputFormat::Text).unwrap();
        assert!(text.contains("Defines `add(a, b)`"));
        assert!(text.contains("Suggestions:"));
        assert!(text.contains("  - Add type hints."));
        assert!(text.contains("  - Add a docstring."));
    }

    #[test]
    fn format_explain_json_outputs_valid_json() {
        let response = AIResponse {
            analysis: "Summary".to_string(),
            execution: String::new(),
            suggestions: vec!["Tip".to_string()],
            metadata: json!({"provider": "local-analyzer"}),
        };

        let json_str = render_explain_output(&response, OutputFormat::Json).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["analysis"], "Summary");
        assert_eq!(parsed["suggestions"][0], "Tip");
    }

    #[test]
    fn infer_language_handles_supported_extensions() {
        assert_eq!(infer_language_from_path(Path::new("main.py")), "python");
        assert_eq!(infer_language_from_path(Path::new("app.js")), "javascript");
        assert_eq!(infer_language_from_path(Path::new("index.ts")), "typescript");
        assert_eq!(infer_language_from_path(Path::new("view.tsx")), "typescript");
    }
}
