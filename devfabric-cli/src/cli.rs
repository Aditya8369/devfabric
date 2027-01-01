use std::env;
use std::path::PathBuf;

use anyhow::{bail, Result};

use crate::ai_client::AiClient;
use crate::commands::{self, DebugInput, DebugOptions, OutputFormat};
use crate::config::Config;

enum DebugParseResult {
    Help,
    Run(DebugOptions),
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
                bail!("Usage: devfabric ai <prompt>");
            }
            commands::ai_command(&args[2..].join(" "))
        }
        "test" => commands::generate_tests(),
        "debug" => match parse_debug_args(&args[2..])? {
            DebugParseResult::Help => {
                print_debug_help();
                Ok(())
            }
            DebugParseResult::Run(options) => {
                let client = AiClient::new(Config::from_env());
                commands::debug_command(options, &client).await
            }
        },
        "deploy" => commands::deploy(),
        other => {
            eprintln!("Unknown command: {}", other);
            print_help();
            std::process::exit(1);
        }
    }
}

fn parse_debug_args(args: &[String]) -> Result<DebugParseResult> {
    let mut format = OutputFormat::Text;
    let mut language: Option<String> = None;
    let mut context = String::new();
    let mut query = "debug".to_string();
    let mut file_path: Option<PathBuf> = None;
    let mut use_stdin = false;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(DebugParseResult::Help),
            "--json" => format = OutputFormat::Json,
            "--stdin" | "-" => use_stdin = true,
            "--format" => {
                let value = next_value(args, &mut i, "--format")?;
                format = parse_output_format(&value)?;
            }
            _ if arg.starts_with("--format=") => {
                let value = &arg["--format=".len()..];
                format = parse_output_format(value)?;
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
                bail!("Unknown option for debug: {}", arg);
            }
            _ => positional.push(arg.clone()),
        }
        i += 1;
    }

    let input = match (file_path, use_stdin, positional.is_empty()) {
        (Some(_), true, _) => bail!("Cannot combine --file with --stdin"),
        (Some(_), false, false) => bail!("Cannot combine --file with inline code arguments"),
        (None, true, false) => bail!("Cannot combine --stdin with inline code arguments"),
        (Some(path), false, true) => DebugInput::File(path),
        (None, true, true) => DebugInput::Stdin,
        (None, false, false) => DebugInput::Inline(positional.join(" ")),
        (None, false, true) => {
            bail!("Usage: devfabric debug [OPTIONS] <code-or-error>\nTry 'devfabric debug --help' for more information.");
        }
    };

    Ok(DebugParseResult::Run(DebugOptions {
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
    println!("  init                  Initialize DevFabric in current directory");
    println!("  ai <prompt>           Send AI query about your codebase");
    println!("  test                  Auto-generate test cases");
    println!("  debug [opts] <input>  Analyze code or error messages for issues");
    println!("  deploy                Deploy your project locally");
    println!("\nRun 'devfabric debug --help' for structured output and file options.");
    println!("Beta Program: https://devfabric.ai/beta");
    println!("Report Issues: https://github.com/devfabric/issues");
}

fn print_debug_help() {
    println!("Usage: devfabric debug [OPTIONS] [<code-or-error>]");
    println!("\nOptions:");
    println!("  -f, --file <PATH>       Read source code from a file");
    println!("      --stdin             Read source code from standard input");
    println!("  -l, --language <LANG>   Language: python, javascript, or typescript");
    println!("  -c, --context <TEXT>    Optional context for debugging analysis");
    println!("  -q, --query <TEXT>      Debugging query (default: debug)");
    println!("      --json              Emit structured JSON findings to stdout");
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
    fn parse_debug_inline_with_json_flag() {
        let args = to_args(&["--json", "--language", "python", "def broken(: pass"]);
        match parse_debug_args(&args).unwrap() {
            DebugParseResult::Run(opts) => {
                assert_eq!(opts.format, OutputFormat::Json);
                assert_eq!(opts.language.as_deref(), Some("python"));
                assert_eq!(opts.input, DebugInput::Inline("def broken(: pass".to_string()));
            }
            DebugParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_debug_file_with_format_equals_json() {
        let args = to_args(&["--file=sample.ts", "--format=json", "-c", "build check"]);
        match parse_debug_args(&args).unwrap() {
            DebugParseResult::Run(opts) => {
                assert_eq!(opts.format, OutputFormat::Json);
                assert_eq!(opts.input, DebugInput::File(PathBuf::from("sample.ts")));
                assert_eq!(opts.context, "build check");
            }
            DebugParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_debug_stdin_defaults_to_text() {
        let args = to_args(&["--stdin"]);
        match parse_debug_args(&args).unwrap() {
            DebugParseResult::Run(opts) => {
                assert_eq!(opts.format, OutputFormat::Text);
                assert_eq!(opts.input, DebugInput::Stdin);
            }
            DebugParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_debug_rejects_invalid_format_and_conflicting_inputs() {
        assert!(parse_debug_args(&to_args(&["--format", "xml", "code"])).is_err());
        assert!(parse_debug_args(&to_args(&["--file", "a.py", "--stdin"])).is_err());
        assert!(parse_debug_args(&to_args(&[])).is_err());
    }
}
