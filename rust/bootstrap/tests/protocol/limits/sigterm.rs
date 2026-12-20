use super::*;
use std::path::Path;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStdout, Command};

const DEADLINE: Duration = Duration::from_secs(30);

fn spawn_daemon(directory: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_dyappd"))
        .current_dir(directory)
        .env_clear()
        .envs(std::env::var_os("LLVM_PROFILE_FILE").map(|path| ("LLVM_PROFILE_FILE", path)))
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "warn,dyapp_bootstrap::node::run::events=info")
        .env("DYAPPD_ROLES", "[\"store\"]")
        .args([
            "--network.id-pow-bits",
            "0",
            "--limits.min-free-mb",
            "0",
            "--limits.requests-per-second",
            "1",
            "--listen",
            "127.0.0.1:0",
            "--metrics.port",
            "0",
            "--storage.dir",
        ])
        .arg(directory)
        .kill_on_drop(true)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

async fn wait_for_listener(stdout: &mut ChildStdout) -> Multiaddr {
    let mut lines = BufReader::new(stdout).lines();
    tokio::time::timeout(DEADLINE, async {
        while let Some(line) = lines.next_line().await.unwrap() {
            if let Some((_, address)) = line.split_once("listening address=") {
                if address.starts_with("/ip4/127.0.0.1/tcp/") {
                    return address.parse().unwrap();
                }
            }
        }
        panic!("dyappd exited before reporting its TCP listener");
    })
    .await
    .expect("dyappd did not report its TCP listener")
}

#[tokio::test]
async fn daemon_sigterm_saves_a_charged_request_budget() {
    let directory = protocol_build_path("daemon-sigterm");
    let mut config = NodeConfig::default();
    config.network.id_pow_bits = 0;
    config.storage.dir = directory.to_path_buf();
    let peer = config.keygen(None).unwrap();

    let mut child = spawn_daemon(directory.path());
    let mut stdout = child.stdout.take().unwrap();
    let address = wait_for_listener(&mut stdout)
        .await
        .with(Protocol::P2p(peer));
    let mut client = connect_quota_client(&address, Keypair::generate_ed25519()).await;
    let before_charge = dyapp_bootstrap::clock::Clock::system().unix();
    let reply = tokio::time::timeout(
        DEADLINE,
        client.profile(profile_request::Request::Get(proto::GetProfile {
            peer_id: vec![0; 32],
        })),
    )
    .await
    .expect("dyappd did not answer the profile request");
    assert_eq!(status(reply.status), Status::NotFound);

    let pid = i32::try_from(child.id().unwrap()).unwrap();
    // SAFETY: this is the PID of the unreaped child process owned by this test.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
    let exit = tokio::time::timeout(DEADLINE, child.wait())
        .await
        .expect("dyappd did not stop after SIGTERM")
        .unwrap();
    assert!(exit.success(), "dyappd stopped with {exit}");
    config.storage.lock().unwrap();

    let db = rusqlite::Connection::open(directory.path().join("abuse.db")).unwrap();
    let (available, refill_at): (i64, i64) = db
        .query_row(
            "SELECT `available`, `refill_at` FROM `buckets` WHERE `namespace` = ?",
            ["requests"],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(available, 0);
    // The manual-clock protocol test checks the exact deadline across a reopen.
    // Here the wall clock only distinguishes a saved deadline from an unset value.
    let earliest = i64::try_from(before_charge.as_nanos()).unwrap();
    assert!(refill_at >= earliest, "saved deadline: {refill_at}");
}
