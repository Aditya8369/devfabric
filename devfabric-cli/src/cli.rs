use std::env;
use std::path::PathBuf;

use anyhow::{bail, Result};

use crate::ai_client::AiClient;
use crate::commands::{self, ExplainInput, ExplainOptions, OutputFormat};
use crate::config::Config;

enum ExplainParseResult {
    Help,
    Run(ExplainOptions),
}

pub async fn run() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    run_with_args(&args).await
}

async fn run_with_args(args: &[String]) -> Result<()> {
    if args.len() < 2 {
        print_help();
        return Ok(());
    }

    match args[1].as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            Ok(())
        }
        "init" => commands::init(),
        "ai" => {
            if args.len() < 3 {
                bail!("Usage: devfabric ai <code-or-prompt>");
            }
            let client = AiClient::new(Config::from_env());
            commands::ai_command(&args[2..].join(" "), &client).await
        }
        "explain" => match parse_explain_args(&args[2..])? {
            ExplainParseResult::Help => {
                print_explain_help();
                Ok(())
            }
            ExplainParseResult::Run(options) => {
                let client = AiClient::new(Config::from_env());
                commands::explain_command(options, &client).await
            }
        },
        "test" => commands::generate_tests(),
        "debug" => {
            if args.len() < 3 {
                bail!("Usage: devfabric debug <error-message>");
            }
            commands::debug_command(&args[2..].join(" "))
        }
        "deploy" => commands::deploy(),
        other => {
            eprintln!("Unknown command: {}", other);
            print_help();
            std::process::exit(1);
        }
    }
}

fn parse_explain_args(args: &[String]) -> Result<ExplainParseResult> {
    let mut format = OutputFormat::Text;
    let mut language: Option<String> = None;
    let mut context = String::new();
    let mut query = "explain".to_string();
    let mut file_path: Option<PathBuf> = None;
    let mut use_stdin = false;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(ExplainParseResult::Help),
            "--json" => format = OutputFormat::Json,
            "--stdin" | "-" => use_stdin = true,
            "--format" => {
                let value = next_value(args, &mut i, "--format")?;
                format = parse_output_format(&value)?;
            }
            _ if arg.starts_with("--format=") => {
                format = parse_output_format(&arg["--format=".len()..])?;
            }
            "-f" | "--file" => {
                let value = next_value(args, &mut i, arg)?;
                file_path = Some(PathBuf::from(value));
            }
            _ if arg.starts_with("--file=") => {
                let value = &arg["--file=".len()..];
                if value.is_empty() {
                    bail!("--file requires a file path");
                }
                file_path = Some(PathBuf::from(value));
            }
            "-l" | "--language" => {
                language = Some(next_value(args, &mut i, arg)?);
            }
            _ if arg.starts_with("--language=") => {
                let value = &arg["--language=".len()..];
                if value.is_empty() {
                    bail!("--language requires a value");
                }
                language = Some(value.to_string());
            }
            "-c" | "--context" => {
                context = next_value(args, &mut i, arg)?;
            }
            _ if arg.starts_with("--context=") => {
                context = arg["--context=".len()..].to_string();
            }
            "-q" | "--query" => {
                query = next_value(args, &mut i, arg)?;
            }
            _ if arg.starts_with("--query=") => {
                query = arg["--query=".len()..].to_string();
            }
            "--" => {
                positional.extend(args[i + 1..].iter().cloned());
                break;
            }
            _ if arg.starts_with('-') => {
                bail!("Unknown option for explain: {}", arg);
            }
            _ => positional.push(arg.clone()),
        }
        i += 1;
    }

    let input = match (file_path, use_stdin, positional.is_empty()) {
        (Some(_), true, _) => bail!("Cannot combine --file with --stdin"),
        (Some(_), false, false) => bail!("Cannot combine --file with inline code arguments"),
        (None, true, false) => bail!("Cannot combine --stdin with inline code arguments"),
        (Some(path), false, true) => ExplainInput::File(path),
        (None, true, true) => ExplainInput::Stdin,
        (None, false, false) => ExplainInput::Inline(positional.join(" ")),
        (None, false, true) => {
            bail!("Usage: devfabric explain [OPTIONS] <code-snippet>\nTry 'devfabric explain --help' for more information.");
        }
    };

    Ok(ExplainParseResult::Run(ExplainOptions {
        input,
        language,
        query,
        context,
        format,
    }))
}

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String> {
    if *index + 1 >= args.len() {
        bail!("Option {} requires a value", flag);
    }
    *index += 1;
    Ok(args[*index].clone())
}

fn parse_output_format(value: &str) -> Result<OutputFormat> {
    match value.trim().to_ascii_lowercase().as_str() {
        "text" => Ok(OutputFormat::Text),
        "json" => Ok(OutputFormat::Json),
        other => bail!("Unsupported output format '{}'. Expected 'text' or 'json'.", other),
    }
}

fn print_help() {
    println!("DevFabric CLI - AI Developer Experience Platform");
    println!("\nCommands:");
    println!("  init                    Initialize DevFabric in current directory");
    println!("  explain [opts] <input>  Explain code and get quality suggestions");
    println!("  ai <code-or-prompt>     Send code explanation query to DevFabric API");
    println!("  test                    Auto-generate test cases");
    println!("  debug <err>             Debug a specific error message");
    println!("  deploy                  Deploy your project locally");
    println!("\nRun 'devfabric explain --help' for file, stdin, and formatting options.");
    println!("Beta Program: https://devfabric.ai/beta");
    println!("Report Issues: https://github.com/devfabric/issues");
}

fn print_explain_help() {
    println!("Usage: devfabric explain [OPTIONS] [<code-snippet>]");
    println!("\nOptions:");
    println!("  -f, --file <PATH>       Read source code from a file");
    println!("      --stdin             Read source code from standard input");
    println!("  -l, --language <LANG>   Language: python, javascript, or typescript");
    println!("  -c, --context <TEXT>    Optional context for the explanation");
    println!("  -q, --query <TEXT>      Explanation focus or question (default: explain)");
    println!("      --json              Emit structured JSON response to stdout");
    println!("      --format <FORMAT>   Output format: text (default) or json");
    println!("  -h, --help              Show this help message");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_explain_file_with_options() {
        let args = to_args(&["--file", "app.py", "--context", "API handler", "--json"]);
        match parse_explain_args(&args).unwrap() {
            ExplainParseResult::Run(opts) => {
                assert_eq!(opts.input, ExplainInput::File(PathBuf::from("app.py")));
                assert_eq!(opts.context, "API handler");
                assert_eq!(opts.format, OutputFormat::Json);
            }
            ExplainParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_explain_inline_with_language() {
        let args = to_args(&["-l", "javascript", "const x = 1;"]);
        match parse_explain_args(&args).unwrap() {
            ExplainParseResult::Run(opts) => {
                assert_eq!(opts.language.as_deref(), Some("javascript"));
                assert_eq!(opts.input, ExplainInput::Inline("const x = 1;".to_string()));
                assert_eq!(opts.format, OutputFormat::Text);
            }
            ExplainParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_explain_rejects_missing_or_conflicting_inputs() {
        assert!(parse_explain_args(&to_args(&[])).is_err());
        assert!(parse_explain_args(&to_args(&["--file", "a.py", "--stdin"])).is_err());
        assert!(parse_explain_args(&to_args(&["--format", "yaml", "x = 1"])).is_err());
    }
}
