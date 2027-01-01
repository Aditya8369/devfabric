use std::env;
use std::path::PathBuf;

use anyhow::{bail, Result};

use crate::ai_client::AiClient;
use crate::commands::{self, OutputFormat, TestInput, TestOptions};
use crate::config::Config;

enum TestParseResult {
    Help,
    Run(TestOptions),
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
        "test" => match parse_test_args(&args[2..])? {
            TestParseResult::Help => {
                print_test_help();
                Ok(())
            }
            TestParseResult::Run(options) => {
                let client = AiClient::new(Config::from_env());
                commands::generate_tests(options, &client).await
            }
        },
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

fn parse_test_args(args: &[String]) -> Result<TestParseResult> {
    let mut format = OutputFormat::Text;
    let mut language: Option<String> = None;
    let mut framework: Option<String> = None;
    let mut file_path: Option<PathBuf> = None;
    let mut use_stdin = false;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(TestParseResult::Help),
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
            "--framework" => {
                framework = Some(next_value(args, &mut i, "--framework")?);
            }
            _ if arg.starts_with("--framework=") => {
                let value = &arg["--framework=".len()..];
                if value.is_empty() {
                    bail!("--framework requires a value");
                }
                framework = Some(value.to_string());
            }
            "--" => {
                positional.extend(args[i + 1..].iter().cloned());
                break;
            }
            _ if arg.starts_with('-') => {
                bail!("Unknown option for test: {}", arg);
            }
            _ => positional.push(arg.clone()),
        }
        i += 1;
    }

    let input = match (file_path, use_stdin, positional.is_empty()) {
        (Some(_), true, _) => bail!("Cannot combine --file with --stdin"),
        (Some(_), false, false) => bail!("Cannot combine --file with inline code arguments"),
        (None, true, false) => bail!("Cannot combine --stdin with inline code arguments"),
        (Some(path), false, true) => TestInput::File(path),
        (None, true, true) => TestInput::Stdin,
        (None, false, false) => TestInput::Inline(positional.join(" ")),
        (None, false, true) => {
            bail!("Usage: devfabric test [OPTIONS] <code-snippet>\nTry 'devfabric test --help' for more information.");
        }
    };

    Ok(TestParseResult::Run(TestOptions {
        input,
        language,
        framework,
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
    println!("  init                 Initialize DevFabric in current directory");
    println!("  ai <prompt>          Send AI query about your codebase");
    println!("  test [opts] <input>  Generate unit test suggestions");
    println!("  debug <err>          Debug a specific error message");
    println!("  deploy               Deploy your project locally");
    println!("\nRun 'devfabric test --help' for file, stdin, and framework options.");
    println!("Beta Program: https://devfabric.ai/beta");
    println!("Report Issues: https://github.com/devfabric/issues");
}

fn print_test_help() {
    println!("Usage: devfabric test [OPTIONS] [<code-snippet>]");
    println!("\nOptions:");
    println!("  -f, --file <PATH>          Read source code from a file");
    println!("      --stdin                Read source code from standard input");
    println!("  -l, --language <LANG>      Language: python, javascript, or typescript");
    println!("      --framework <NAME>     Testing framework (default: pytest or jest)");
    println!("      --json                 Emit structured JSON response to stdout");
    println!("      --format <FORMAT>      Output format: text (default) or json");
    println!("  -h, --help                 Show this help message");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_test_file_with_framework_and_json() {
        let args = to_args(&["--file", "calc.py", "--framework", "pytest", "--json"]);
        match parse_test_args(&args).unwrap() {
            TestParseResult::Run(opts) => {
                assert_eq!(opts.input, TestInput::File(PathBuf::from("calc.py")));
                assert_eq!(opts.framework.as_deref(), Some("pytest"));
                assert_eq!(opts.format, OutputFormat::Json);
            }
            TestParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_test_inline_js() {
        let args = to_args(&["-l", "javascript", "function add(a, b) { return a + b; }"]);
        match parse_test_args(&args).unwrap() {
            TestParseResult::Run(opts) => {
                assert_eq!(opts.language.as_deref(), Some("javascript"));
                assert_eq!(
                    opts.input,
                    TestInput::Inline("function add(a, b) { return a + b; }".to_string())
                );
                assert_eq!(opts.format, OutputFormat::Text);
            }
            TestParseResult::Help => panic!("expected Run"),
        }
    }

    #[test]
    fn parse_test_rejects_conflicting_or_missing_inputs() {
        assert!(parse_test_args(&to_args(&[])).is_err());
        assert!(parse_test_args(&to_args(&["--file", "a.py", "--stdin"])).is_err());
        assert!(parse_test_args(&to_args(&["--format", "xml", "def f(): pass"])).is_err());
    }
}
