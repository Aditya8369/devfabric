use std::env;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_help();
        return Ok(());
    }

    match args[1].as_str() {
        "--version" | "-V" => {
            println!("devfabric-cli {}", env!("CARGO_PKG_VERSION"));
        }
        "init" => commands::init()?,
        "ai" => {
            if args.len() < 3 {
                eprintln!("Usage: devfabric ai <prompt>");
                std::process::exit(1);
            }
            commands::ai_command(&args[2..].join(" "))?
        }
        "test" => commands::generate_tests()?,
        "debug" => {
            if args.len() < 3 {
                eprintln!("Usage: devfabric debug <error-message>");
                std::process::exit(1);
            }
            commands::debug_command(&args[2..].join(" "))?
        }
        "deploy" => commands::deploy()?,
        _ => {
            print_help();
        }
    }

    Ok(())
}

#[allow(dead_code)]
mod config {
    use std::env;

    pub fn get_api_url() -> String {
        env::var("DEVFABRIC_API_URL").unwrap_or_else(|_| "http://localhost:8000".to_string())
    }
    pub fn get_api_key() -> Option<String> {
        env::var("DEVFABRIC_API_KEY").ok()
    }
}

mod commands {
    pub fn init() -> Result<(), Box<dyn std::error::Error>> {
        println!("Initializing DevFabric...");
        Ok(())
    }

    pub fn ai_command(prompt: &str) -> Result<(), Box<dyn std::error::Error>> {
        println!("Sending AI query: {}", prompt);
        Ok(())
    }

    pub fn generate_tests() -> Result<(), Box<dyn std::error::Error>> {
        println!("Generating test cases...");
        Ok(())
    }

    pub fn debug_command(error: &str) -> Result<(), Box<dyn std::error::Error>> {
        println!("Debugging: {}", error);
        Ok(())
    }

    pub fn deploy() -> Result<(), Box<dyn std::error::Error>> {
        println!("Deploying locally...");
        Ok(())
    }
}

fn print_help() {
    println!("DevFabric CLI - AI Developer Experience Platform");
    println!("\nCommands:");
    println!("  init          Initialize DevFabric in current directory");
    println!("  ai <prompt>   Send AI query about your codebase");
    println!("  test          Auto-generate test cases");
    println!("  debug <err>   Debug a specific error message");
    println!("  deploy        Deploy your project locally");
    println!("\nOptions:");
    println!("  -V, --version  Print version information");
    println!("\nBeta Program: https://devfabric.ai/beta");
    println!("Report Issues: https://github.com/devfabric/issues");
}

#[cfg(test)]
mod tests {
    #[test]
    fn package_version_is_valid_semver() {
        let version = env!("CARGO_PKG_VERSION");
        let parts: Vec<&str> = version.split('.').collect();
        assert_eq!(
            parts.len(),
            3,
            "CARGO_PKG_VERSION should be MAJOR.MINOR.PATCH"
        );
        for part in parts {
            assert!(
                part.parse::<u64>().is_ok(),
                "version segment '{part}' should be numeric"
            );
        }
    }
}
