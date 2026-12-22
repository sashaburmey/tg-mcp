mod args;
mod config;
mod format;
mod login;
mod server;
mod session;
mod telegram;

use std::process::ExitCode;

const USAGE: &str = "tg-mcp: читання Telegram через MCP

  tg-mcp          MCP-сервер по stdio (запускає Claude)
  tg-mcp login    вхід у Telegram, один раз у терміналі";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match (args.as_slice(), config::Paths::from_env()) {
        (["--help" | "-h"], _) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        (_, Err(e)) => Err(e),
        ([] | ["serve"], Ok(paths)) => server::run(paths).await,
        (["login"], Ok(paths)) => login::run(&paths).await,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tg-mcp: {e:#}");
            ExitCode::FAILURE
        }
    }
}
