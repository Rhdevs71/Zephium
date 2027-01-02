use std::path::Path;

use base64::Engine;
use basunanda_agent_host::*;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

struct AllowAll;
impl Approver for AllowAll {
    fn approve(&self, _a: &str, _c: Capability, _t: &str) -> bool {
        true
    }
}

fn keypair() -> Ed25519KeyPair {
    let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap()
}

fn paired_host(dir: &Path, approver: Box<dyn Approver>) -> (AgentHost, Ed25519KeyPair, String) {
    let mut host = AgentHost::open(dir.to_path_buf(), approver).unwrap();
    let code = host.begin_pairing();
    let kp = keypair();
    let pub_b64 = base64::engine::general_purpose::STANDARD.encode(kp.public_key().as_ref());
    let agent = host
        .complete_pairing(&code, "test-agent", &pub_b64)
        .unwrap();
    (host, kp, agent.id)
}

fn session(host: &mut AgentHost, kp: &Ed25519KeyPair, agent_id: &str) -> String {
    let nonce = host.auth_challenge(agent_id).unwrap();
    let sig = kp.sign(auth_message(agent_id, &nonce).as_bytes());
    host.auth_verify(
        agent_id,
        &base64::engine::general_purpose::STANDARD.encode(sig.as_ref()),
    )
    .unwrap()
}

#[test]
fn policy_matrix_modes_0_to_4() {
    let mut p = AgentPolicy::default();
    assert_eq!(p.mode, SecurityMode::AskAlways, "default minta izin");
    assert_eq!(p.evaluate(Capability::FilesRead, "x"), Decision::Ask);
    p.mode = SecurityMode::Off;
    assert_eq!(p.evaluate(Capability::FilesRead, "x"), Decision::Deny);
    p.mode = SecurityMode::AskOnce;
    assert_eq!(p.evaluate(Capability::FilesRead, "x"), Decision::Ask);
    p.remembered_grants.insert("files.read|x".into());
    assert_eq!(p.evaluate(Capability::FilesRead, "x"), Decision::Allow);
    p.mode = SecurityMode::Trusted;
    assert_eq!(p.evaluate(Capability::FilesRead, "x"), Decision::Deny);
    p.unlocked.insert(Capability::FilesRead);
    assert_eq!(p.evaluate(Capability::FilesRead, "x"), Decision::Allow);
    p.mode = SecurityMode::FullAccess;
    assert_eq!(p.evaluate(Capability::FilesList, "y"), Decision::Allow);
    p.overrides
        .insert(Capability::FilesList, Override::AlwaysAsk);
    assert_eq!(p.evaluate(Capability::FilesList, "y"), Decision::Ask);
}

#[test]
fn pairing_auth_and_revoke() {
    let dir = tempfile::tempdir().unwrap();
    let (mut host, kp, id) = paired_host(dir.path(), Box::new(AllowAll));
    let token = session(&mut host, &kp, &id);
    assert!(!token.is_empty());
    // Tanda tangan salah ditolak.
    let nonce = host.auth_challenge(&id).unwrap();
    let other = keypair();
    let bad = other.sign(auth_message(&id, &nonce).as_bytes());
    assert!(host
        .auth_verify(
            &id,
            &base64::engine::general_purpose::STANDARD.encode(bad.as_ref())
        )
        .is_err());
    // Cabut: sesi lama mati, challenge baru ditolak.
    host.revoke(&id).unwrap();
    assert!(host.auth_challenge(&id).is_err());
    assert!(host.files_list(&token, Path::new(".")).is_err());
}

#[test]
fn files_read_only_within_unlocked_root() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("docs");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("hello.txt"), "halo basunanda").unwrap();
    std::fs::write(dir.path().join("secret.txt"), "rahasia").unwrap();
    let (mut host, kp, id) = paired_host(&dir.path().join("host"), Box::new(AllowAll));
    // Belum unlock: ditolak walau approver mengizinkan.
    let token = session(&mut host, &kp, &id);
    assert!(host.files_read(&token, Path::new("hello.txt")).is_err());
    host.unlock_root(&id, root.clone()).unwrap();
    let entries = host.files_list(&token, Path::new(".")).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "hello.txt");
    assert_eq!(
        host.files_read(&token, Path::new("hello.txt")).unwrap(),
        b"halo basunanda"
    );
    // Traversal keluar root dan path kredensial ditolak.
    assert!(host.files_read(&token, Path::new("../secret.txt")).is_err());
    assert!(host
        .files_read(&token, Path::new(".ssh/id_ed25519"))
        .is_err());
}

#[test]
fn mode1_denies_without_user_approval() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("docs");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "a").unwrap();
    let (mut host, kp, id) = paired_host(&dir.path().join("host"), Box::new(DenyAllApprover));
    host.unlock_root(&id, root).unwrap();
    let token = session(&mut host, &kp, &id);
    assert!(host.files_read(&token, Path::new("a.txt")).is_err());
    // Naik ke Mode 4 oleh pengguna: jalan tanpa tanya.
    host.set_mode(&id, SecurityMode::FullAccess).unwrap();
    assert_eq!(host.files_read(&token, Path::new("a.txt")).unwrap(), b"a");
    // Mode 0: connect pun ditolak.
    host.set_mode(&id, SecurityMode::Off).unwrap();
    assert!(host.files_read(&token, Path::new("a.txt")).is_err());
}

#[test]
fn audit_chain_detects_tampering() {
    let dir = tempfile::tempdir().unwrap();
    let (host, _kp, _id) = paired_host(dir.path(), Box::new(AllowAll));
    drop(host);
    let audit = dir.path().join("audit.jsonl");
    assert!(AuditLog::verify(&audit));
    let text = std::fs::read_to_string(&audit).unwrap();
    std::fs::write(&audit, text.replace("paired", "forged")).unwrap();
    assert!(!AuditLog::verify(&audit));
}

#[test]
fn json_transport_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut host = AgentHost::open(dir.path().to_path_buf(), Box::new(AllowAll)).unwrap();
    let code = host.begin_pairing();
    let kp = keypair();
    let pub_b64 = base64::engine::general_purpose::STANDARD.encode(kp.public_key().as_ref());
    let resp = handle_request(
        &mut host,
        &serde_json::json!({"method":"pairing.complete","params":{"code":code,"name":"a","public_key":pub_b64}})
            .to_string(),
    );
    assert!(resp.contains("\"ok\":true"), "{resp}");
    let bad = handle_request(&mut host, "bukan json");
    assert!(bad.contains("\"ok\":false"));
}

fn exec_req(command: &str) -> ExecRequest {
    ExecRequest {
        command: command.to_string(),
        ..Default::default()
    }
}

#[test]
fn exec_mode4_runs_and_mode1_asks() {
    let dir = tempfile::tempdir().unwrap();
    // Mode 1 + approver menolak: command tidak jalan.
    let (mut host, kp, id) = paired_host(&dir.path().join("h1"), Box::new(DenyAllApprover));
    let token = session(&mut host, &kp, &id);
    assert!(host.exec_run(&token, &exec_req("echo halo")).is_err());
    // Mode 4: langsung jalan, output tertangkap, exit code 0.
    host.set_mode(&id, SecurityMode::FullAccess).unwrap();
    let poll = host
        .exec_run(&token, &exec_req("echo halo-basunanda"))
        .unwrap();
    assert_eq!(poll.status, JobStatus::Exited { code: Some(0) });
    let out: String = poll.chunks.iter().map(|c| c.text.as_str()).collect();
    assert!(out.contains("halo-basunanda"), "{out}");
}

#[test]
fn exec_hard_denies_credentials_even_mode4() {
    let dir = tempfile::tempdir().unwrap();
    let (mut host, kp, id) = paired_host(dir.path(), Box::new(AllowAll));
    host.set_mode(&id, SecurityMode::FullAccess).unwrap();
    let token = session(&mut host, &kp, &id);
    assert!(host
        .exec_run(&token, &exec_req("cat ~/.ssh/id_ed25519"))
        .is_err());
    assert!(host.exec_run(&token, &exec_req("cat cert.pem")).is_err());
}

#[test]
fn exec_timeout_kills_and_stderr_captured() {
    let dir = tempfile::tempdir().unwrap();
    let (mut host, kp, id) = paired_host(dir.path(), Box::new(AllowAll));
    host.set_mode(&id, SecurityMode::FullAccess).unwrap();
    let token = session(&mut host, &kp, &id);
    // Shell Auto di Windows adalah PowerShell: sintaks redirect dan sleep
    // Unix tidak berlaku di sana, dan startup-nya lebih lambat.
    let mut req = if cfg!(windows) {
        exec_req("[Console]::Error.WriteLine('ke-stderr'); Start-Sleep -Seconds 30")
    } else {
        exec_req("echo ke-stderr 1>&2; sleep 5")
    };
    // Batas Windows harus jauh di atas startup PowerShell di runner CI yang
    // sibuk (ribuan test paralel): dengan 3 detik, WriteLine bisa belum
    // sempat jalan saat proses dibunuh dan stderr kosong. Sleep tetap jauh
    // di atas batas supaya statusnya tetap TimedOut.
    req.timeout_secs = Some(if cfg!(windows) { 8 } else { 1 });
    let poll = host.exec_run(&token, &req).unwrap();
    assert_eq!(poll.status, JobStatus::TimedOut);
    assert!(
        poll.chunks
            .iter()
            .any(|c| c.stream == "stderr" && c.text.contains("ke-stderr")),
        "stderr chunk missing; chunks: {:?}",
        poll.chunks
    );
}

#[test]
fn exec_streaming_poll_write_kill() {
    let dir = tempfile::tempdir().unwrap();
    let (mut host, kp, id) = paired_host(dir.path(), Box::new(AllowAll));
    host.set_mode(&id, SecurityMode::Trusted).unwrap();
    // Mode 3 belum unlock exec: ditolak. Sesudah unlock: jalan.
    let token = session(&mut host, &kp, &id);
    // `cat` di PowerShell adalah alias Get-Content, bukan echo stdin.
    let echo_stdin = if cfg!(windows) {
        "while ($line = [Console]::In.ReadLine()) { [Console]::Out.WriteLine($line); [Console]::Out.Flush() }"
    } else {
        "cat"
    };
    assert!(host.exec_start(&token, &exec_req(echo_stdin)).is_err());
    host.unlock_capability(&id, Capability::ExecRun).unwrap();
    let job = host.exec_start(&token, &exec_req(echo_stdin)).unwrap();
    host.exec_write(&token, &job, "ping\n").unwrap();
    let mut seen = String::new();
    // Startup PowerShell bisa melewati 1 detik; berhenti begitu terlihat.
    for _ in 0..250 {
        let poll = host.exec_poll(&token, &job, 0).unwrap();
        seen = poll.chunks.iter().map(|c| c.text.as_str()).collect();
        if seen.contains("ping") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(seen.contains("ping"), "{seen}");
    host.exec_kill(&token, &job).unwrap();
    let poll = host.exec_poll(&token, &job, 0).unwrap();
    assert_eq!(poll.status, JobStatus::Killed);
}

#[test]
fn mode_off_beats_always_ask_override() {
    let mut p = AgentPolicy {
        mode: SecurityMode::Off,
        ..Default::default()
    };
    p.overrides.insert(Capability::ExecRun, Override::AlwaysAsk);
    assert_eq!(p.evaluate(Capability::ExecRun, "echo x"), Decision::Deny);
}

#[test]
fn files_read_rejects_oversize_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("docs");
    std::fs::create_dir_all(&root).unwrap();
    let big = std::fs::File::create(root.join("big.bin")).unwrap();
    big.set_len(16 * 1024 * 1024 + 1).unwrap();
    drop(big);
    let (mut host, kp, id) = paired_host(&dir.path().join("host"), Box::new(AllowAll));
    host.unlock_root(&id, root).unwrap();
    let token = session(&mut host, &kp, &id);
    assert!(host.files_read(&token, Path::new("big.bin")).is_err());
}

#[cfg(unix)]
#[test]
fn symlink_to_credentials_inside_root_denied() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("home");
    std::fs::create_dir_all(root.join(".ssh")).unwrap();
    std::fs::write(root.join(".ssh").join("id_ed25519"), "kunci").unwrap();
    std::os::unix::fs::symlink(
        root.join(".ssh").join("id_ed25519"),
        root.join("tautan-bersih"),
    )
    .unwrap();
    let (mut host, kp, id) = paired_host(&dir.path().join("host"), Box::new(AllowAll));
    host.unlock_root(&id, root).unwrap();
    let token = session(&mut host, &kp, &id);
    assert!(host.files_read(&token, Path::new("tautan-bersih")).is_err());
    let entries = host.files_list(&token, Path::new(".")).unwrap();
    assert!(entries.iter().all(|e| e.name != ".ssh"), "{entries:?}");
}
