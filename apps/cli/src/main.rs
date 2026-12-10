mod invoke;
mod mcp;
mod stdio;
use anyhow::{Context, Result, ensure};
use clap::Parser;
use rl_platform::EngineProfile;
use rl_protocol::operations;
use serde_json::{Value, json};
use std::{io::Write, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(
    version,
    about = "Rocket League LAN Companion profile client",
    after_help = "Run 'rl-cli list' for operations and 'rl-cli describe NAME' for inputs and effects. Actions return a job_id. Read its outcome with get_job. Supply --request-id to replay the same submission."
)]
struct Args {
    /// Profile directory. Defaults to the current user's companion data.
    #[arg(long)]
    profile: Option<PathBuf>,
    /// A UUID used to deduplicate a retried action.
    #[arg(long)]
    request_id: Option<String>,
    /// Explicitly start the profile to look up a saved job after an idle shutdown.
    #[arg(long)]
    start_if_stopped: bool,
    /// list, describe, mcp, or a shared application operation.
    #[arg(default_value = "list")]
    operation: String,
    /// JSON object, '-' to read it from stdin, or a name for describe.
    arguments: Option<String>,
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<ExitCode> {
    let args = Args::parse();
    ensure!(
        !args.start_if_stopped || args.operation == "get_job",
        "--start-if-stopped accompanies get_job. Use the start operation for other workflows."
    );
    let result = match args.operation.as_str() {
        "list" => json!(operations().iter().map(|s| &s.name).collect::<Vec<_>>()),
        "describe" => {
            let name = args.arguments.context("Supply the operation name")?;
            serde_json::to_value(
                operations()
                    .iter()
                    .find(|s| s.name == name)
                    .context("Unknown operation. Use list.")?,
            )?
        }
        "mcp" => {
            mcp::serve(EngineProfile::resolve(args.profile.as_deref())?).await?;
            return Ok(ExitCode::SUCCESS);
        }
        _ => match invoke::invoke(&args).await {
            Ok(value) => value,
            Err(error) => {
                json_line(&json!({"error": error}))?;
                return Ok(ExitCode::FAILURE);
            }
        },
    };
    json_line(&result)?;
    Ok(ExitCode::SUCCESS)
}

fn json_line(value: &Value) -> Result<()> {
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, value)?;
    out.write_all(b"\n")?;
    Ok(())
}
