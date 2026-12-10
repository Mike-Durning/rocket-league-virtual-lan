mod playtest;
mod visit;

use anyhow::{Result, ensure};
use rl_protocol::RoomInvite;
use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

fn read_invite(input: impl BufRead) -> Result<RoomInvite> {
    // The protocol accepts up to 8192 encoded bytes, plus the link prefix and CRLF.
    let limit = 8192 + "rllan://join/".len() as u64 + 2;
    let mut line = String::new();
    input.take(limit + 1).read_line(&mut line)?;
    ensure!(line.len() as u64 <= limit, "The invitation is too long");
    ensure!(
        !line.trim().is_empty(),
        "Copy an invitation from the host room first"
    );
    RoomInvite::decode(&line)
        .map_err(|_| anyhow::anyhow!("Invalid invitation. Use Copy invitation in the host room"))
}

#[tokio::main]
async fn main() -> ExitCode {
    let interactive = io::stdin().is_terminal();
    let outcome: Result<()> = async {
        if interactive {
            writeln!(
                io::stdout(),
                "Paste the host's room invitation, then press Enter."
            )?;
        }
        let invite = read_invite(io::stdin().lock())?;
        playtest::run(invite).await
    }
    .await;
    let status = match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(
                io::stderr(),
                "FAIL  {}",
                format!("{error:#}").escape_debug()
            );
            ExitCode::FAILURE
        }
    };
    if interactive {
        let _ = writeln!(io::stdout(), "Press Enter to close the test guest.");
        let _ = io::stdin().read_line(&mut String::new());
    }
    status
}
