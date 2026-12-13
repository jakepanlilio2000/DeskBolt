mod client;
mod playbook;
mod sync;
mod update;
use deskbolt_proto::{SystemSnapshot, phonebook::default_phonebook_path};
use std::{
    env,
    io::{self, IsTerminal, Read},
    path::PathBuf,
    process::ExitCode,
};

const HELP: &str = "DeskBolt CLI
  deskbolt-cli sync --mirror <local-dir> <saved-host>:<remote-dir>
  deskbolt-cli inspect --json <saved-host>
  deskbolt-cli snapshot --json <saved-host>

  deskbolt-cli playbook <plan.json|plan.toml> <results.json> --csv <report.csv> --html <report.html>
  deskbolt-cli verify-update <binary> <manifest.json> <signature.hex> <public-key.hex>

For remote requests, use a saved name or UUID and supply the password on standard input.
Set DESKBOLT_USER for named accounts and supply a second line for a six-digit code if required.
Set DESKBOLT_PHONEBOOK to select another address book.";

#[derive(Debug, PartialEq)]
enum Action {
    Help,
    Sync(PathBuf, String, String),
    Report([PathBuf; 4]),
    Verify([PathBuf; 4]),
    Snapshot(String),
    Inspect(String),
}

fn parse(args: &[String]) -> Result<Action, String> {
    match args {
        [cmd, binary, manifest, sig, key] if cmd == "verify-update" => Ok(Action::Verify(
            [binary, manifest, sig, key].map(PathBuf::from),
        )),
        [cmd, plan, results, csv, table, html, page]
            if cmd == "playbook" && csv == "--csv" && html == "--html" =>
        {
            Ok(Action::Report(
                [plan, results, table, page].map(PathBuf::from),
            ))
        }
        [cmd, flag, local, dest] if cmd == "sync" && flag == "--mirror" && !local.is_empty() => {
            let (host, remote) = dest
                .split_once(':')
                .ok_or("Expected a saved host and destination.")?;
            if host.trim().is_empty() || remote.trim().is_empty() {
                return Err("Missing host or directory.".into());
            }
            Ok(Action::Sync(local.into(), host.into(), remote.into()))
        }
        [flag] if matches!(flag.as_str(), "-h" | "--help") => Ok(Action::Help),
        [cmd, json, host] if cmd == "inspect" && json == "--json" && !host.trim().is_empty() => {
            Ok(Action::Inspect(host.clone()))
        }
        [cmd, json, host] if cmd == "snapshot" && json == "--json" && !host.trim().is_empty() => {
            Ok(Action::Snapshot(host.clone()))
        }
        _ => Err(format!("Invalid arguments.\n{HELP}")),
    }
}
fn credentials() -> Result<client::Login, String> {
    if io::stdin().is_terminal() {
        return Err("Supply the host password through standard input.".into());
    }
    let mut data = Vec::new();
    io::stdin()
        .take(4097)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 4096 {
        return Err("Password input too long.".into());
    }
    if data.last() == Some(&b'\n') {
        data.pop();
        if data.last() == Some(&b'\r') {
            data.pop();
        }
    }
    let username = env::var("DESKBOLT_USER").ok();
    let mut lines = data.split(|b| *b == b'\n');
    let password = lines.next().unwrap_or_default();
    let password = password.strip_suffix(b"\r").unwrap_or(password);
    let totp = lines.next();
    if password.is_empty()
        || lines.next().is_some()
        || username
            .as_ref()
            .is_some_and(|s| s.trim().is_empty() || s.len() > 64)
        || totp.is_some_and(|code| {
            username.is_none() || code.len() != 6 || !code.iter().all(u8::is_ascii_digit)
        })
    {
        return Err("Expected a password and an optional six-digit account code.".into());
    }
    Ok(client::Login {
        username,
        password: password.to_vec(),
        totp: totp.map(|b| String::from_utf8_lossy(b).into_owned()),
    })
}
fn json(snapshot: &SystemSnapshot) -> Result<String, String> {
    serde_json::to_string(snapshot).map_err(|e| e.to_string())
}
async fn run() -> Result<(), String> {
    let action = parse(&env::args().skip(1).collect::<Vec<_>>())?;
    let db = env::var_os("DESKBOLT_PHONEBOOK")
        .map(PathBuf::from)
        .unwrap_or_else(default_phonebook_path);
    match action {
        Action::Verify(paths) => {
            let verified = update::check(&paths)?;
            println!("Verified {} for {}", verified.version, verified.target);
        }
        Action::Report(paths) => playbook::report(&paths)?,
        Action::Sync(local, host, remote) => {
            let endpoint = client::Endpoint::load(&db, &host)?;
            let mut session = client::Session::connect(
                endpoint,
                credentials()?,
                deskbolt_proto::SessionMode::FileTransfer,
            )
            .await?;
            let count = sync::mirror(&mut session, &local, &remote).await?;
            println!("Verified {count} uploaded files.");
        }
        Action::Help => println!("{HELP}"),
        Action::Snapshot(ref host) | Action::Inspect(ref host) => {
            let endpoint = client::Endpoint::load(&db, host)?;
            let mut session = client::Session::connect(
                endpoint,
                credentials()?,
                deskbolt_proto::SessionMode::FullControl,
            )
            .await?;
            if matches!(action, Action::Inspect(_)) {
                println!(
                    "{}",
                    serde_json::to_string(&session.health().await?).map_err(|e| e.to_string())?
                );
            } else {
                println!("{}", json(&session.snapshot().await?)?);
            }
        }
    }
    Ok(())
}
#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_only_complete_snapshot_requests() {
        let parse_line = |line: &str| {
            parse(
                &line
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            parse_line("snapshot --json lab").unwrap(),
            Action::Snapshot("lab".into())
        );
        assert_eq!(
            parse_line("sync --mirror docs lab:C:/data").unwrap(),
            Action::Sync("docs".into(), "lab".into(), "C:/data".into())
        );
        for line in [
            "sync --mirror docs lab:",
            "sync --mirror docs :/tmp",
            "",
            "snapshot",
            "snapshot --json",
            "snapshot --json lab extra",
            "snapshot --password secret",
        ] {
            assert!(parse_line(line).is_err());
        }
    }
    #[test]
    fn snapshot_json_preserves_nested_values_and_escapes() {
        let snapshot = client::tests::fixture();
        let parsed: SystemSnapshot = serde_json::from_str(&json(&snapshot).unwrap()).unwrap();
        assert_eq!(snapshot, parsed);
        assert_eq!(parsed.disks[0].total_bytes, 10_000_000_000);
    }
}
