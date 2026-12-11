use std::collections::HashMap;

use clap::{Parser, Subcommand};

use crate::server::server;

#[derive(Parser)]
#[command(name = "inzibat")]
#[command(about = "A lightweight HTTP mock server for microservices testing and development")]
#[command(
    long_about = r#"Inzibat (from Turkish, meaning "Military Police") is a small, fully-customizable
mock service intended for use as a lightweight HTTP mock server.

It reads simple configuration files (JSON/TOML/YAML) and serves mock responses,
allowing teams to simulate downstream services during development and integration testing."#
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Path to the configuration file
    #[arg(short, long, global = true)]
    pub config: Option<String>,

    /// Use the global config file (~/.inzibat.config.json)
    #[arg(short, long, global = true)]
    pub global: bool,

    /// Enable request recording to capture incoming HTTP traffic
    #[arg(short, long, global = true)]
    pub record: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the Inzibat mock server
    #[command(alias = "s", alias = "server", alias = "start-server")]
    Start,

    /// Create a new route interactively
    #[command(alias = "c")]
    Create {
        /// Path to the configuration file
        #[arg(short, long)]
        config: Option<String>,

        /// Use the global config file
        #[arg(short, long)]
        global: bool,
    },

    /// List all routes
    #[command(alias = "ls", alias = "l", alias = "list-routes")]
    List {
        /// Path to the configuration file
        #[arg(short, long)]
        config: Option<String>,

        /// Use the global config file
        #[arg(short, long)]
        global: bool,
    },

    /// Manage request recordings
    Record {
        #[command(subcommand)]
        action: RecordAction,
    },
}

#[derive(Subcommand)]
pub enum RecordAction {
    /// List recorded requests
    #[command(alias = "ls", alias = "l")]
    List {
        /// Address of the running inzibat server
        #[arg(short, long, default_value = "localhost:8080")]
        addr: String,
    },

    /// Export recorded session to a file
    #[command(alias = "e")]
    Export {
        /// Address of the running inzibat server
        #[arg(short, long, default_value = "localhost:8080")]
        addr: String,

        /// Output file path
        #[arg(short, long, default_value = "recorded-session.json")]
        output: String,

        /// Export format: json or inzibat
        #[arg(short, long, default_value = "json")]
        format: String,
    },

    /// Clear all recorded requests
    #[command(alias = "clr")]
    Clear {
        /// Address of the running inzibat server
        #[arg(short, long, default_value = "localhost:8080")]
        addr: String,
    },
}

pub async fn execute(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        None | Some(Commands::Start) => {
            let config_file = cli.config.unwrap_or_default();
            server::start_server(&config_file, cli.global, cli.record).await?;
        }

        Some(Commands::Create { config, global }) => {
            create_route(config.as_deref(), global)?;
        }

        Some(Commands::List { config, global }) => {
            list_routes(config.as_deref(), global)?;
        }

        Some(Commands::Record { action }) => {
            handle_record(action).await?;
        }
    }

    Ok(())
}

fn create_route(
    config_file: Option<&str>,
    is_global: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::config::model::*;
    use dialoguer::{Confirm, Input, Select};

    let methods = vec!["GET", "POST", "PUT", "PATCH", "DELETE"];
    let route_types = vec!["Mock", "Client (Proxy)"];

    let path: String = Input::new()
        .with_prompt("Route Path")
        .default("/users".to_string())
        .interact_text()?;

    let method_idx = Select::new()
        .with_prompt("HTTP Method")
        .items(&methods)
        .default(0)
        .interact()?;

    let route_type_idx = Select::new()
        .with_prompt("Route Type")
        .items(&route_types)
        .default(0)
        .interact()?;

    let route = match route_type_idx {
        0 => {
            // Mock
            let status_str: String = Input::new()
                .with_prompt("Status Code")
                .default("200".to_string())
                .interact_text()?;

            let status_code: u16 = status_str.parse()?;

            let body_type = Select::new()
                .with_prompt("Body Type")
                .items(&["Body (JSON object)", "BodyString (string)", "Skip"])
                .default(2)
                .interact()?;

            let fake_response = match body_type {
                0 => {
                    let body_str: String = Input::new()
                        .with_prompt("Body JSON")
                        .default(r#"{"message": "ok"}"#.to_string())
                        .interact_text()?;
                    let body: HttpBody = serde_json::from_str(&body_str)?;
                    FakeResponse {
                        status_code,
                        headers: HashMap::new(),
                        body: Some(body),
                        body_string: None,
                    }
                }
                1 => {
                    let body_string: String = Input::new()
                        .with_prompt("Body String")
                        .default("OK".to_string())
                        .interact_text()?;
                    FakeResponse {
                        status_code,
                        headers: HashMap::new(),
                        body: None,
                        body_string: Some(body_string),
                    }
                }
                _ => FakeResponse {
                    status_code,
                    headers: HashMap::new(),
                    body: None,
                    body_string: None,
                },
            };

            Route {
                method: methods[method_idx].to_string(),
                path,
                request_to: None,
                fake_response: Some(fake_response),
            }
        }
        1 => {
            // Client (Proxy)
            let host: String = Input::new()
                .with_prompt("Target Host URL")
                .default("http://localhost:8081".to_string())
                .interact_text()?;

            let target_path: String = Input::new()
                .with_prompt("Target Path")
                .default("/api/users".to_string())
                .interact_text()?;

            let target_method_idx = Select::new()
                .with_prompt("Target HTTP Method")
                .items(&methods)
                .default(0)
                .interact()?;

            let pass_body = Confirm::new()
                .with_prompt("Pass With Request Body?")
                .default(false)
                .interact()?;

            let pass_headers = Confirm::new()
                .with_prompt("Pass With Request Headers?")
                .default(false)
                .interact()?;

            let in_error_500 = Confirm::new()
                .with_prompt("Return 500 on Error?")
                .default(false)
                .interact()?;

            Route {
                method: methods[method_idx].to_string(),
                path,
                request_to: Some(RequestTo {
                    method: methods[target_method_idx].to_string(),
                    headers: HashMap::new(),
                    body: None,
                    host,
                    path: target_path,
                    pass_with_request_body: pass_body,
                    pass_with_request_headers: pass_headers,
                    in_error_return_500: in_error_500,
                    circuit_breaker: None,
                }),
                fake_response: None,
            }
        }
        _ => unreachable!(),
    };

    let cfg_path =
        crate::config::config::resolve_config_path_public(is_global, config_file.unwrap_or(""))?;
    let mut cfg = crate::config::config::read_or_create_config(&cfg_path)?;
    cfg.routes.push(route);
    crate::config::config::write_config(&cfg, &cfg_path)?;

    tracing::info!(config_file = %cfg_path, "Route created successfully");

    Ok(())
}

fn list_routes(
    config_file: Option<&str>,
    is_global: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let loader = crate::config::config::new_loader(is_global, config_file.unwrap_or(""))?;
    let cfg = loader.read()?;

    println!("{:<10} {:<30} TYPE", "METHOD", "PATH");
    println!("{}", "-".repeat(55));

    for route in &cfg.routes {
        let route_type = if route.request_to.is_some() {
            "PROXY"
        } else if route.fake_response.is_some() {
            "MOCK"
        } else {
            "UNKNOWN"
        };

        println!("{:<10} {:<30} {}", route.method, route.path, route_type);
    }

    Ok(())
}

async fn handle_record(action: RecordAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        RecordAction::List { addr } => {
            let url = format!("http://{}/_inzibat/recorder/entries", addr);
            let resp = reqwest::get(&url).await?;
            let entries: Vec<crate::recorder::model::RecordedEntry> = resp.json().await?;

            if entries.is_empty() {
                println!("No recorded requests.");
                return Ok(());
            }

            println!(
                "{:<8} {:<20} {:<8} {:<10} TIMESTAMP",
                "METHOD", "PATH", "STATUS", "DURATION"
            );
            println!("{}", "-".repeat(70));

            for entry in &entries {
                println!(
                    "{:<8} {:<20} {:<8} {:<10} {}",
                    entry.request.method,
                    entry.request.path,
                    entry.response.status_code,
                    format!("{}ms", entry.duration_ms),
                    entry.timestamp,
                );
            }
        }

        RecordAction::Export {
            addr,
            output,
            format,
        } => {
            let url = format!("http://{}/_inzibat/recorder/session", addr);
            let resp = reqwest::get(&url).await?;
            let session: crate::recorder::model::RecordedSession = resp.json().await?;

            if session.entries.is_empty() {
                println!("No recorded requests to export.");
                return Ok(());
            }

            match format.as_str() {
                "json" => {
                    let json = serde_json::to_string_pretty(&session)?;
                    std::fs::write(&output, json)?;
                    tracing::info!(file = %output, entries = session.entries.len(), "Session exported as JSON");
                }
                "inzibat" => {
                    let cfg = crate::recorder::converter::convert_to_inzibat_config(session, 0);
                    crate::config::config::write_config(&cfg, &output)?;
                    tracing::info!(file = %output, "Session exported as inzibat config");
                }
                _ => {
                    return Err(format!("unsupported format: {}", format).into());
                }
            }
        }

        RecordAction::Clear { addr } => {
            let url = format!("http://{}/_inzibat/recorder/clear", addr);
            let client = reqwest::Client::new();
            let resp = client.post(&url).send().await?;

            if resp.status().is_success() {
                println!("All recorded requests cleared.");
            } else {
                return Err(format!("unexpected response: {}", resp.status()).into());
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn test_cli_parse_no_args() {
        let cli = Cli::parse_from(["inzibat"]);
        assert!(cli.command.is_none());
        assert!(cli.config.is_none());
        assert!(!cli.global);
        assert!(!cli.record);
    }

    #[test]
    fn test_cli_parse_start() {
        let cli = Cli::parse_from(["inzibat", "start"]);
        assert!(matches!(cli.command, Some(Commands::Start)));
    }

    #[test]
    fn test_cli_parse_start_alias_s() {
        let cli = Cli::parse_from(["inzibat", "s"]);
        assert!(matches!(cli.command, Some(Commands::Start)));
    }

    #[test]
    fn test_cli_parse_start_alias_server() {
        let cli = Cli::parse_from(["inzibat", "server"]);
        assert!(matches!(cli.command, Some(Commands::Start)));
    }

    #[test]
    fn test_cli_parse_list() {
        let cli = Cli::parse_from(["inzibat", "list"]);
        assert!(matches!(cli.command, Some(Commands::List { .. })));
    }

    #[test]
    fn test_cli_parse_list_alias_ls() {
        let cli = Cli::parse_from(["inzibat", "ls"]);
        assert!(matches!(cli.command, Some(Commands::List { .. })));
    }

    #[test]
    fn test_cli_parse_create() {
        let cli = Cli::parse_from(["inzibat", "create"]);
        assert!(matches!(cli.command, Some(Commands::Create { .. })));
    }

    #[test]
    fn test_cli_parse_create_alias_c() {
        let cli = Cli::parse_from(["inzibat", "c"]);
        assert!(matches!(cli.command, Some(Commands::Create { .. })));
    }

    #[test]
    fn test_cli_parse_record_list() {
        let cli = Cli::parse_from(["inzibat", "record", "list"]);
        match cli.command {
            Some(Commands::Record {
                action: RecordAction::List { addr },
            }) => {
                assert_eq!(addr, "localhost:8080");
            }
            _ => panic!("expected Record List"),
        }
    }

    #[test]
    fn test_cli_parse_record_list_custom_addr() {
        let cli = Cli::parse_from(["inzibat", "record", "list", "--addr", "myhost:3000"]);
        match cli.command {
            Some(Commands::Record {
                action: RecordAction::List { addr },
            }) => {
                assert_eq!(addr, "myhost:3000");
            }
            _ => panic!("expected Record List"),
        }
    }

    #[test]
    fn test_cli_parse_record_export() {
        let cli = Cli::parse_from(["inzibat", "record", "export"]);
        match cli.command {
            Some(Commands::Record {
                action:
                    RecordAction::Export {
                        addr,
                        output,
                        format,
                    },
            }) => {
                assert_eq!(addr, "localhost:8080");
                assert_eq!(output, "recorded-session.json");
                assert_eq!(format, "json");
            }
            _ => panic!("expected Record Export"),
        }
    }

    #[test]
    fn test_cli_parse_record_export_custom() {
        let cli = Cli::parse_from([
            "inzibat",
            "record",
            "export",
            "--addr",
            "host:9090",
            "--output",
            "out.json",
            "--format",
            "inzibat",
        ]);
        match cli.command {
            Some(Commands::Record {
                action:
                    RecordAction::Export {
                        addr,
                        output,
                        format,
                    },
            }) => {
                assert_eq!(addr, "host:9090");
                assert_eq!(output, "out.json");
                assert_eq!(format, "inzibat");
            }
            _ => panic!("expected Record Export"),
        }
    }

    #[test]
    fn test_cli_parse_record_clear() {
        let cli = Cli::parse_from(["inzibat", "record", "clear"]);
        match cli.command {
            Some(Commands::Record {
                action: RecordAction::Clear { addr },
            }) => {
                assert_eq!(addr, "localhost:8080");
            }
            _ => panic!("expected Record Clear"),
        }
    }

    #[test]
    fn test_cli_parse_with_config_flag() {
        let cli = Cli::parse_from(["inzibat", "--config", "my-config.json"]);
        assert_eq!(cli.config, Some("my-config.json".into()));
    }

    #[test]
    fn test_cli_parse_with_global_flag() {
        let cli = Cli::parse_from(["inzibat", "--global"]);
        assert!(cli.global);
    }

    #[test]
    fn test_cli_parse_with_record_flag() {
        let cli = Cli::parse_from(["inzibat", "--record"]);
        assert!(cli.record);
    }

    #[test]
    fn test_cli_parse_short_flags() {
        let cli = Cli::parse_from(["inzibat", "-c", "cfg.yaml", "-g", "-r"]);
        assert_eq!(cli.config, Some("cfg.yaml".into()));
        assert!(cli.global);
        assert!(cli.record);
    }

    #[test]
    fn test_cli_parse_list_with_config() {
        let cli = Cli::parse_from(["inzibat", "list", "--config", "routes.json"]);
        match cli.command {
            Some(Commands::List { config, global }) => {
                assert_eq!(config, Some("routes.json".into()));
                assert!(!global);
            }
            _ => panic!("expected List"),
        }
    }

    #[test]
    fn test_cli_parse_record_export_alias_e() {
        let cli = Cli::parse_from(["inzibat", "record", "e"]);
        assert!(matches!(
            cli.command,
            Some(Commands::Record {
                action: RecordAction::Export { .. }
            })
        ));
    }

    #[test]
    fn test_cli_parse_record_clear_alias_clr() {
        let cli = Cli::parse_from(["inzibat", "record", "clr"]);
        assert!(matches!(
            cli.command,
            Some(Commands::Record {
                action: RecordAction::Clear { .. }
            })
        ));
    }

    #[tokio::test]
    async fn test_execute_start_no_config() {
        let cli = Cli {
            command: Some(Commands::Start),
            config: Some("/tmp/nonexistent_inzibat_config_12345.json".into()),
            global: false,
            record: false,
        };
        let result = execute(cli).await;
        assert!(result.is_err());
    }

    #[test]
    fn test_list_routes_with_config() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        std::io::Write::write_all(
            &mut f,
            r#"{"serverPort":8080,"routes":[{"method":"GET","path":"/test","fakeResponse":{"statusCode":200,"headers":{}}}]}"#.as_bytes(),
        ).unwrap();

        let result = list_routes(Some(f.path().to_str().unwrap()), false);
        assert!(result.is_ok());
    }
}
