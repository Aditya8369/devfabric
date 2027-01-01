use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::ai_client::{AiClient, TestGenerationRequest, TestGenerationResponse};

/// Output format for `devfabric test`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
}

/// Source of code input for `devfabric test`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestInput {
    Inline(String),
    File(PathBuf),
    Stdin,
}

/// Parsed options for `devfabric test`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestOptions {
    pub input: TestInput,
    pub language: Option<String>,
    pub framework: Option<String>,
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

/// Request test generation from `/api/ai/generate-tests` and display the result.
pub async fn generate_tests(options: TestOptions, client: &AiClient) -> Result<()> {
    let (code, inferred_language) = resolve_test_input(&options.input)?;
    if code.trim().is_empty() {
        bail!("Source code must not be empty.");
    }

    let language = options
        .language
        .as_deref()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .unwrap_or(inferred_language);

    let framework = options
        .framework
        .as_deref()
        .map(|f| f.trim().to_lowercase())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| default_framework_for_language(&language).to_string());

    let payload = TestGenerationRequest {
        language,
        code,
        framework,
    };

    let response = client.generate_tests(&payload).await?;
    let rendered = render_tests_output(&response, options.format)?;
    println!("{}", rendered);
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

/// Render a `TestGenerationResponse` in the requested output format.
pub fn render_tests_output(
    response: &TestGenerationResponse,
    format: OutputFormat,
) -> Result<String> {
    match format {
        OutputFormat::Json => {
            serde_json::to_string_pretty(response).context("Failed to serialize tests as JSON")
        }
        OutputFormat::Text => Ok(format_tests_text(response)),
    }
}

/// Format a `TestGenerationResponse` for human-readable terminal display.
pub fn format_tests_text(response: &TestGenerationResponse) -> String {
    if response.tests.is_empty() {
        return format!(
            "No test suggestions generated ({} / {}).",
            response.language, response.framework
        );
    }

    let mut sections = vec![format!(
        "Generated {} test suggestion(s) ({} / {}):",
        response.count, response.language, response.framework
    )];

    for (idx, snippet) in response.tests.iter().enumerate() {
        sections.push(format!("--- Test {} ---\n{}", idx + 1, snippet.trim()));
    }

    sections.join("\n\n")
}

fn resolve_test_input(input: &TestInput) -> Result<(String, String)> {
    match input {
        TestInput::Inline(text) => Ok((text.clone(), "python".to_string())),
        TestInput::File(path) => {
            let content = fs::read_to_string(path)
                .with_context(|| format!("Failed to read file: {}", path.display()))?;
            let language = infer_language_from_path(path).to_string();
            Ok((content, language))
        }
        TestInput::Stdin => {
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

/// Match the dashboard's default testing framework for each language.
pub fn default_framework_for_language(language: &str) -> &'static str {
    match language {
        "javascript" | "typescript" => "jest",
        _ => "pytest",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn format_tests_text_renders_snippets() {
        let response = TestGenerationResponse {
            tests: vec!["def test_add_happy_path():\n    assert True".to_string()],
            count: 1,
            language: "python".to_string(),
            framework: "pytest".to_string(),
            metadata: json!({"provider": "local-analyzer"}),
        };

        let text = render_tests_output(&response, OutputFormat::Text).unwrap();
        assert!(text.contains("Generated 1 test suggestion(s) (python / pytest):"));
        assert!(text.contains("--- Test 1 ---"));
        assert!(text.contains("def test_add_happy_path():"));
    }

    #[test]
    fn format_tests_json_outputs_structured_response() {
        let response = TestGenerationResponse {
            tests: vec!["describe('fn', () => {});".to_string()],
            count: 1,
            language: "javascript".to_string(),
            framework: "jest".to_string(),
            metadata: json!({"provider": "local-analyzer"}),
        };

        let json_str = render_tests_output(&response, OutputFormat::Json).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["count"], 1);
        assert_eq!(parsed["language"], "javascript");
        assert_eq!(parsed["framework"], "jest");
        assert_eq!(parsed["tests"][0], "describe('fn', () => {});");
    }

    #[test]
    fn defaults_match_dashboard_behavior() {
        assert_eq!(default_framework_for_language("python"), "pytest");
        assert_eq!(default_framework_for_language("javascript"), "jest");
        assert_eq!(default_framework_for_language("typescript"), "jest");
        assert_eq!(infer_language_from_path(Path::new("utils.ts")), "typescript");
    }
}
