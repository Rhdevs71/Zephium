//! Basunanda Agent Host (fase H1): proses pendamping terpisah dari browser.
//!
//! Fondasi: pairing Ed25519 per agent, policy mode keamanan 0-4 (default
//! Mode 1: apa-apa minta izin), audit log append-only berantai hash, dan
//! kemampuan file read-only di folder yang di-unlock pengguna. Transport
//! saat ini loopback JSON-lines; Tailscale/tsnet menyusul di fase H3 lewat
//! antarmuka yang sama, tanpa mengubah policy.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_bytes(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    SystemRandom::new()
        .fill(&mut buf)
        .expect("system RNG unavailable");
    buf
}

// ---------------------------------------------------------------- policy

/// Tingkatan mode keamanan per agent (plan v2). Default agent baru: Mode 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecurityMode {
    /// 0 Mati: tidak bisa connect sama sekali.
    Off,
    /// 1 Paranoid: setiap aksi minta izin, tanpa ingat pilihan.
    #[default]
    AskAlways,
    /// 2 Tanya Sekali: grant per kemampuan+target bisa diingat.
    AskOnce,
    /// 3 Terpercaya: kemampuan ter-unlock jalan, di luar itu ditolak.
    Trusted,
    /// 4 Full Akses Lepas: semua jalan tanpa tanya; log tetap hidup.
    FullAccess,
}

impl SecurityMode {
    pub fn level(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::AskAlways => 1,
            Self::AskOnce => 2,
            Self::Trusted => 3,
            Self::FullAccess => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    FilesList,
    FilesRead,
    ExecRun,
}

impl Capability {
    pub fn name(self) -> &'static str {
        match self {
            Self::FilesList => "files.list",
            Self::FilesRead => "files.read",
            Self::ExecRun => "exec.run",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentPolicy {
    pub mode: SecurityMode,
    /// Kemampuan yang di-unlock pengguna (relevan di Mode 3).
    #[serde(default)]
    pub unlocked: BTreeSet<Capability>,
    /// Override per kemampuan di atas preset mode.
    #[serde(default)]
    pub overrides: BTreeMap<Capability, Override>,
    /// Grant Mode 2 yang diingat: "capability|target".
    #[serde(default)]
    pub remembered_grants: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Override {
    AlwaysAsk,
    AlwaysDeny,
}

impl AgentPolicy {
    pub fn evaluate(&self, cap: Capability, target: &str) -> Decision {
        // Mode 0 mati total: override tidak boleh menghidupkannya lagi.
        if self.mode == SecurityMode::Off {
            return Decision::Deny;
        }
        if let Some(o) = self.overrides.get(&cap) {
            return match o {
                Override::AlwaysAsk => Decision::Ask,
                Override::AlwaysDeny => Decision::Deny,
            };
        }
        match self.mode {
            SecurityMode::Off => Decision::Deny,
            SecurityMode::AskAlways => Decision::Ask,
            SecurityMode::AskOnce => {
                if self
                    .remembered_grants
                    .contains(&format!("{}|{}", cap.name(), target))
                {
                    Decision::Allow
                } else {
                    Decision::Ask
                }
            }
            SecurityMode::Trusted => {
                if self.unlocked.contains(&cap) {
                    Decision::Allow
                } else {
                    Decision::Deny
                }
            }
            SecurityMode::FullAccess => Decision::Allow,
        }
    }
}

/// Pintu persetujuan pengguna. Implementasi UI menyusul; default menolak,
/// sehingga Mode 1/2 tidak pernah diam-diam mengizinkan.
pub trait Approver: Send + Sync {
    fn approve(&self, agent_id: &str, cap: Capability, target: &str) -> bool;
}

pub struct DenyAllApprover;
impl Approver for DenyAllApprover {
    fn approve(&self, _a: &str, _c: Capability, _t: &str) -> bool {
        false
    }
}

// ---------------------------------------------------------------- agents

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    /// Kunci publik Ed25519 mentah, base64.
    pub public_key_b64: String,
    pub policy: AgentPolicy,
    /// Folder yang di-unlock pengguna untuk agent ini (read-only di H1).
    #[serde(default)]
    pub file_roots: Vec<PathBuf>,
    pub paired_at: u64,
    #[serde(default)]
    pub revoked: bool,
}

impl Agent {
    pub fn fingerprint(&self) -> String {
        let key = base64::engine::general_purpose::STANDARD
            .decode(&self.public_key_b64)
            .unwrap_or_default();
        hex(digest(&SHA256, &key).as_ref())
    }
}

struct PendingPairing {
    code: String,
    expires_at: u64,
}

struct Session {
    agent_id: String,
    expires_at: u64,
}

// ---------------------------------------------------------------- audit

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub at: u64,
    pub agent_id: Option<String>,
    pub action: String,
    pub target: String,
    pub outcome: String,
    pub prev_hash: String,
    pub hash: String,
}

/// Audit log append-only JSONL dengan rantai hash: mengubah baris lama
/// memutus rantai dan terdeteksi `verify`.
pub struct AuditLog {
    path: PathBuf,
    last_hash: String,
}

impl AuditLog {
    pub fn open(path: PathBuf) -> std::io::Result<Self> {
        let last_hash = match fs::read_to_string(&path) {
            Ok(text) => text
                .lines()
                .last()
                .and_then(|l| serde_json::from_str::<AuditEvent>(l).ok())
                .map(|e| e.hash)
                .unwrap_or_else(|| "genesis".to_string()),
            Err(_) => "genesis".to_string(),
        };
        Ok(Self { path, last_hash })
    }

    pub fn record(
        &mut self,
        agent_id: Option<&str>,
        action: &str,
        target: &str,
        outcome: &str,
    ) -> std::io::Result<()> {
        let at = now_unix();
        let material = format!(
            "{}|{}|{}|{}|{}|{}",
            self.last_hash,
            at,
            agent_id.unwrap_or("-"),
            action,
            target,
            outcome
        );
        let hash = hex(digest(&SHA256, material.as_bytes()).as_ref());
        let event = AuditEvent {
            at,
            agent_id: agent_id.map(str::to_string),
            action: action.to_string(),
            target: target.to_string(),
            outcome: outcome.to_string(),
            prev_hash: self.last_hash.clone(),
            hash: hash.clone(),
        };
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(file, "{}", serde_json::to_string(&event).unwrap())?;
        self.last_hash = hash;
        Ok(())
    }

    pub fn verify(path: &Path) -> bool {
        let Ok(text) = fs::read_to_string(path) else {
            return false;
        };
        let mut prev = "genesis".to_string();
        for line in text.lines() {
            let Ok(e) = serde_json::from_str::<AuditEvent>(line) else {
                return false;
            };
            if e.prev_hash != prev {
                return false;
            }
            let material = format!(
                "{}|{}|{}|{}|{}|{}",
                e.prev_hash,
                e.at,
                e.agent_id.as_deref().unwrap_or("-"),
                e.action,
                e.target,
                e.outcome
            );
            if hex(digest(&SHA256, material.as_bytes()).as_ref()) != e.hash {
                return false;
            }
            prev = e.hash;
        }
        true
    }
}

// ---------------------------------------------------------------- host

pub struct AgentHost {
    data_dir: PathBuf,
    agents: BTreeMap<String, Agent>,
    pending: Option<PendingPairing>,
    challenges: HashMap<String, (String, u64)>, // agent_id -> (nonce hex, expiry)
    sessions: HashMap<String, Session>,         // token -> session
    jobs: HashMap<String, ExecJob>,             // job_id -> exec job
    audit: AuditLog,
    approver: Box<dyn Approver>,
}

#[derive(Debug)]
pub enum HostError {
    Denied(String),
    NotFound(String),
    Invalid(String),
    Io(std::io::Error),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Denied(m) | Self::NotFound(m) | Self::Invalid(m) => write!(f, "{m}"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}
impl From<std::io::Error> for HostError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

type HostResult<T> = Result<T, HostError>;

impl AgentHost {
    pub fn open(data_dir: PathBuf, approver: Box<dyn Approver>) -> HostResult<Self> {
        fs::create_dir_all(&data_dir)?;
        let agents = match fs::read_to_string(data_dir.join("agents.json")) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => BTreeMap::new(),
        };
        let audit = AuditLog::open(data_dir.join("audit.jsonl"))?;
        Ok(Self {
            data_dir,
            agents,
            pending: None,
            challenges: HashMap::new(),
            sessions: HashMap::new(),
            jobs: HashMap::new(),
            audit,
            approver,
        })
    }

    fn persist(&self) -> HostResult<()> {
        let tmp = self.data_dir.join("agents.json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(&self.agents).unwrap())?;
        fs::rename(&tmp, self.data_dir.join("agents.json"))?;
        Ok(())
    }

    /// Pengguna memulai pairing dari UI Host: kode sekali pakai 8 karakter.
    pub fn begin_pairing(&mut self) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
        let code: String = random_bytes(8)
            .iter()
            .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
            .collect();
        self.pending = Some(PendingPairing {
            code: code.clone(),
            expires_at: now_unix() + 300,
        });
        let _ = self.audit.record(None, "pairing.begin", "-", "code_issued");
        code
    }

    /// Agent menukar kode + kunci publiknya. Mode awal selalu AskAlways.
    pub fn complete_pairing(
        &mut self,
        code: &str,
        name: &str,
        public_key_b64: &str,
    ) -> HostResult<Agent> {
        let pending = self
            .pending
            .take()
            .ok_or_else(|| HostError::Denied("no pairing in progress".into()))?;
        if pending.expires_at < now_unix() || pending.code != code {
            let _ = self.audit.record(None, "pairing.complete", name, "denied");
            return Err(HostError::Denied("invalid or expired pairing code".into()));
        }
        let key = base64::engine::general_purpose::STANDARD
            .decode(public_key_b64)
            .map_err(|_| HostError::Invalid("public key is not base64".into()))?;
        if key.len() != 32 {
            return Err(HostError::Invalid(
                "Ed25519 public key must be 32 bytes".into(),
            ));
        }
        let agent = Agent {
            id: hex(&random_bytes(8)),
            name: name.to_string(),
            public_key_b64: public_key_b64.to_string(),
            policy: AgentPolicy::default(),
            file_roots: Vec::new(),
            paired_at: now_unix(),
            revoked: false,
        };
        self.agents.insert(agent.id.clone(), agent.clone());
        self.persist()?;
        let _ = self
            .audit
            .record(Some(&agent.id), "pairing.complete", name, "paired");
        Ok(agent)
    }

    pub fn revoke(&mut self, agent_id: &str) -> HostResult<()> {
        let agent = self
            .agents
            .get_mut(agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        agent.revoked = true;
        self.sessions.retain(|_, s| s.agent_id != agent_id);
        self.persist()?;
        let _ = self
            .audit
            .record(Some(agent_id), "agent.revoke", "-", "revoked");
        Ok(())
    }

    pub fn set_mode(&mut self, agent_id: &str, mode: SecurityMode) -> HostResult<()> {
        let agent = self
            .agents
            .get_mut(agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        agent.policy.mode = mode;
        self.persist()?;
        let _ = self.audit.record(
            Some(agent_id),
            "policy.mode",
            &mode.level().to_string(),
            "changed",
        );
        Ok(())
    }

    /// Pengguna meng-unlock kemampuan untuk agent (relevan di Mode 3).
    pub fn unlock_capability(&mut self, agent_id: &str, cap: Capability) -> HostResult<()> {
        let agent = self
            .agents
            .get_mut(agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        agent.policy.unlocked.insert(cap);
        self.persist()?;
        let _ = self
            .audit
            .record(Some(agent_id), "policy.unlock", cap.name(), "unlocked");
        Ok(())
    }

    pub fn unlock_root(&mut self, agent_id: &str, root: PathBuf) -> HostResult<()> {
        let canonical = root.canonicalize()?;
        let agent = self
            .agents
            .get_mut(agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        if !agent.file_roots.contains(&canonical) {
            agent.file_roots.push(canonical.clone());
        }
        self.persist()?;
        let _ = self.audit.record(
            Some(agent_id),
            "files.unlock_root",
            &canonical.display().to_string(),
            "unlocked",
        );
        Ok(())
    }

    /// Challenge autentikasi: agent menandatangani nonce dengan kunci privat.
    pub fn auth_challenge(&mut self, agent_id: &str) -> HostResult<String> {
        let agent = self
            .agents
            .get(agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        if agent.revoked || agent.policy.mode == SecurityMode::Off {
            return Err(HostError::Denied("agent is off or revoked".into()));
        }
        let nonce = hex(&random_bytes(32));
        self.challenges
            .insert(agent_id.to_string(), (nonce.clone(), now_unix() + 120));
        Ok(nonce)
    }

    pub fn auth_verify(&mut self, agent_id: &str, signature_b64: &str) -> HostResult<String> {
        let (nonce, expiry) = self
            .challenges
            .remove(agent_id)
            .ok_or_else(|| HostError::Denied("no challenge issued".into()))?;
        if expiry < now_unix() {
            return Err(HostError::Denied("challenge expired".into()));
        }
        let agent = self
            .agents
            .get(agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        let key = base64::engine::general_purpose::STANDARD
            .decode(&agent.public_key_b64)
            .unwrap_or_default();
        let sig = base64::engine::general_purpose::STANDARD
            .decode(signature_b64)
            .map_err(|_| HostError::Invalid("signature is not base64".into()))?;
        let message = auth_message(agent_id, &nonce);
        UnparsedPublicKey::new(&ED25519, &key)
            .verify(message.as_bytes(), &sig)
            .map_err(|_| {
                let _ = self.audit.record(Some(agent_id), "auth", "-", "denied");
                HostError::Denied("signature verification failed".into())
            })?;
        let token = hex(&random_bytes(32));
        self.sessions.insert(
            token.clone(),
            Session {
                agent_id: agent_id.to_string(),
                expires_at: now_unix() + 3600,
            },
        );
        let _ = self
            .audit
            .record(Some(agent_id), "auth", "-", "session_issued");
        Ok(token)
    }

    fn agent_for_session(&self, token: &str) -> HostResult<&Agent> {
        let session = self
            .sessions
            .get(token)
            .filter(|s| s.expires_at >= now_unix())
            .ok_or_else(|| HostError::Denied("invalid or expired session".into()))?;
        let agent = self
            .agents
            .get(&session.agent_id)
            .ok_or_else(|| HostError::NotFound("unknown agent".into()))?;
        if agent.revoked || agent.policy.mode == SecurityMode::Off {
            return Err(HostError::Denied("agent is off or revoked".into()));
        }
        Ok(agent)
    }

    fn authorize(&mut self, token: &str, cap: Capability, target: &str) -> HostResult<Agent> {
        let agent = self.agent_for_session(token)?.clone();
        match agent.policy.evaluate(cap, target) {
            Decision::Allow => Ok(agent),
            Decision::Ask => {
                if self.approver.approve(&agent.id, cap, target) {
                    let _ =
                        self.audit
                            .record(Some(&agent.id), cap.name(), target, "approved_by_user");
                    Ok(agent)
                } else {
                    let _ = self
                        .audit
                        .record(Some(&agent.id), cap.name(), target, "denied");
                    Err(HostError::Denied("user approval required".into()))
                }
            }
            Decision::Deny => {
                let _ = self
                    .audit
                    .record(Some(&agent.id), cap.name(), target, "denied");
                Err(HostError::Denied("capability not unlocked".into()))
            }
        }
    }

    fn touches_credentials(path: &Path) -> bool {
        path.components().any(|part| {
            if let Component::Normal(name) = part {
                let name = name.to_string_lossy().to_lowercase();
                matches!(name.as_str(), ".ssh" | ".gnupg" | ".aws" | "credentials")
                    || name.ends_with(".pem")
                    || name.ends_with(".key")
            } else {
                false
            }
        })
    }

    /// Selesaikan path di dalam root ter-unlock; tolak traversal, symlink
    /// keluar root, dan hard-deny kredensial dikenal di semua mode H1.
    fn resolve_in_roots(agent: &Agent, requested: &Path) -> HostResult<PathBuf> {
        if agent.file_roots.is_empty() {
            return Err(HostError::Denied(
                "no folder unlocked for this agent".into(),
            ));
        }
        if Self::touches_credentials(requested) {
            return Err(HostError::Denied("credential paths are hard-denied".into()));
        }
        let candidate = if requested.is_absolute() {
            requested.to_path_buf()
        } else {
            agent.file_roots[0].join(requested)
        };
        let canonical = candidate
            .canonicalize()
            .map_err(|_| HostError::NotFound("path not found".into()))?;
        // Symlink di dalam root tidak boleh menyelundupkan path kredensial
        // yang namanya bersih di path permintaan (mis. root = home).
        if Self::touches_credentials(&canonical) {
            return Err(HostError::Denied("credential paths are hard-denied".into()));
        }
        if agent
            .file_roots
            .iter()
            .any(|root| canonical.starts_with(root))
        {
            Ok(canonical)
        } else {
            Err(HostError::Denied("path escapes unlocked folders".into()))
        }
    }

    pub fn files_list(&mut self, token: &str, requested: &Path) -> HostResult<Vec<FileEntry>> {
        let agent = self.authorize(
            token,
            Capability::FilesList,
            &requested.display().to_string(),
        )?;
        let dir = Self::resolve_in_roots(&agent, requested)?;
        let mut entries = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if Self::touches_credentials(Path::new(&entry.file_name())) {
                continue;
            }
            let meta = entry.metadata()?;
            entries.push(FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: meta.is_dir(),
                size: meta.len(),
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let _ = self.audit.record(
            Some(&agent.id),
            "files.list",
            &dir.display().to_string(),
            "ok",
        );
        Ok(entries)
    }

    pub fn files_read(&mut self, token: &str, requested: &Path) -> HostResult<Vec<u8>> {
        let agent = self.authorize(
            token,
            Capability::FilesRead,
            &requested.display().to_string(),
        )?;
        let file = Self::resolve_in_roots(&agent, requested)?;
        // Batas keras: berkas raksasa di root tidak boleh meng-OOM host.
        const MAX_READ_BYTES: u64 = 16 * 1024 * 1024;
        if fs::metadata(&file)?.len() > MAX_READ_BYTES {
            return Err(HostError::Denied("file exceeds 16 MiB read limit".into()));
        }
        let mut buf = Vec::new();
        fs::File::open(&file)?
            .take(MAX_READ_BYTES + 1)
            .read_to_end(&mut buf)?;
        if buf.len() as u64 > MAX_READ_BYTES {
            return Err(HostError::Denied("file exceeds 16 MiB read limit".into()));
        }
        let _ = self.audit.record(
            Some(&agent.id),
            "files.read",
            &file.display().to_string(),
            &format!("ok:{}bytes", buf.len()),
        );
        Ok(buf)
    }
}

pub fn auth_message(agent_id: &str, nonce_hex: &str) -> String {
    format!("basunanda-auth-v1:{agent_id}:{nonce_hex}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

// ---------------------------------------------------------------- exec (H2)

/// Shell untuk exec. Auto: PowerShell di Windows, sh di macOS/Linux.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shell {
    #[default]
    Auto,
    PowerShell,
    Sh,
    Cmd,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExecRequest {
    pub command: String,
    #[serde(default)]
    pub shell: Shell,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    /// None = tanpa batas waktu (pilihan pengguna); Some = bunuh sesudahnya.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum JobStatus {
    Running,
    Exited { code: Option<i32> },
    Killed,
    TimedOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecChunk {
    pub stream: String, // "stdout" | "stderr"
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecPoll {
    pub status: JobStatus,
    pub chunks: Vec<ExecChunk>,
    /// Kursor berikutnya untuk poll lanjutan.
    pub cursor: usize,
}

struct ExecJob {
    agent_id: String,
    command: String,
    child: Child,
    rx: Receiver<ExecChunk>,
    chunks: Vec<ExecChunk>,
    status: JobStatus,
    started: Instant,
    timeout: Option<Duration>,
    stdin: Option<std::process::ChildStdin>,
}

fn shell_command(shell: Shell, command: &str) -> Command {
    let resolved = match shell {
        Shell::Auto => {
            if cfg!(windows) {
                Shell::PowerShell
            } else {
                Shell::Sh
            }
        }
        other => other,
    };
    match resolved {
        Shell::PowerShell => {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-Command", command]);
            c
        }
        Shell::Cmd => {
            let mut c = Command::new("cmd.exe");
            c.args(["/C", command]);
            c
        }
        _ => {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", command]);
            c
        }
    }
}

/// Hard-deny kredensial di semua mode, termasuk Mode 4: command yang
/// menyentuh path/berkas kredensial dikenal tidak pernah dijalankan.
fn command_touches_credentials(command: &str) -> bool {
    let lower = command.to_lowercase().replace('\\', "/");
    const NEEDLES: &[&str] = &[
        ".ssh/",
        ".gnupg/",
        ".aws/",
        "id_ed25519",
        "id_rsa",
        ".pem",
        ".key",
        "credentials",
        ".netrc",
    ];
    NEEDLES.iter().any(|n| lower.contains(n))
}

impl AgentHost {
    /// Mulai command sebagai job streaming. Policy mode yang sama dengan
    /// file: Mode 1 minta izin per command, Mode 2 grant per command persis
    /// bisa diingat, Mode 3 hanya bila exec.run ter-unlock, Mode 4 langsung.
    pub fn exec_start(&mut self, token: &str, req: &ExecRequest) -> HostResult<String> {
        if req.command.trim().is_empty() {
            return Err(HostError::Invalid("empty command".into()));
        }
        if command_touches_credentials(&req.command) {
            let agent = self.agent_for_session(token)?.clone();
            let _ = self
                .audit
                .record(Some(&agent.id), "exec.run", &req.command, "hard_denied");
            return Err(HostError::Denied("credential paths are hard-denied".into()));
        }
        let agent = self.authorize(token, Capability::ExecRun, &req.command)?;
        let mut cmd = shell_command(req.shell, &req.command);
        if let Some(cwd) = &req.cwd {
            if !cwd.is_dir() {
                return Err(HostError::Invalid("cwd is not a directory".into()));
            }
            cmd.current_dir(cwd);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        let (tx, rx) = channel::<ExecChunk>();
        for (stream, pipe) in [
            (
                "stdout",
                child
                    .stdout
                    .take()
                    .map(|p| Box::new(p) as Box<dyn Read + Send>),
            ),
            (
                "stderr",
                child
                    .stderr
                    .take()
                    .map(|p| Box::new(p) as Box<dyn Read + Send>),
            ),
        ] {
            if let Some(mut pipe) = pipe {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let mut buf = [0u8; 8192];
                    loop {
                        match pipe.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                let _ = tx.send(ExecChunk {
                                    stream: stream.to_string(),
                                    text: String::from_utf8_lossy(&buf[..n]).into_owned(),
                                });
                            }
                        }
                    }
                });
            }
        }
        let stdin = child.stdin.take();
        let job_id = hex(&random_bytes(8));
        self.jobs.insert(
            job_id.clone(),
            ExecJob {
                agent_id: agent.id.clone(),
                command: req.command.clone(),
                child,
                rx,
                chunks: Vec::new(),
                status: JobStatus::Running,
                started: Instant::now(),
                timeout: req.timeout_secs.map(Duration::from_secs),
                stdin,
            },
        );
        let _ = self
            .audit
            .record(Some(&agent.id), "exec.run", &req.command, "started");
        Ok(job_id)
    }

    fn job_mut(&mut self, token: &str, job_id: &str) -> HostResult<&mut ExecJob> {
        let agent = self.agent_for_session(token)?.clone();
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| HostError::NotFound("unknown job".into()))?;
        if job.agent_id != agent.id {
            return Err(HostError::Denied("job belongs to another agent".into()));
        }
        Ok(job)
    }

    /// Ambil output baru sejak `cursor` dan status terkini. Timeout yang
    /// diatur pengguna ditegakkan di sini: lewat batas, proses dibunuh.
    pub fn exec_poll(&mut self, token: &str, job_id: &str, cursor: usize) -> HostResult<ExecPoll> {
        let agent_id = self.agent_for_session(token)?.id.clone();
        let (status, chunks, next_cursor, finished) = {
            let job = self.job_mut(token, job_id)?;
            while let Ok(chunk) = job.rx.try_recv() {
                job.chunks.push(chunk);
            }
            if job.status == JobStatus::Running {
                if let Some(limit) = job.timeout {
                    if job.started.elapsed() > limit {
                        let _ = job.child.kill();
                        let _ = job.child.wait();
                        // Drain what the reader threads captured before the
                        // kill, as the exit path does; stderr written just
                        // before the deadline must not be lost.
                        let grace = Instant::now() + Duration::from_millis(200);
                        while let Some(left) = grace.checked_duration_since(Instant::now()) {
                            match job.rx.recv_timeout(left) {
                                Ok(chunk) => job.chunks.push(chunk),
                                Err(_) => break,
                            }
                        }
                        job.status = JobStatus::TimedOut;
                    }
                }
                if job.status == JobStatus::Running {
                    if let Ok(Some(exit)) = job.child.try_wait() {
                        // Beri thread pembaca kesempatan menguras pipe.
                        std::thread::sleep(Duration::from_millis(10));
                        while let Ok(chunk) = job.rx.try_recv() {
                            job.chunks.push(chunk);
                        }
                        job.status = JobStatus::Exited { code: exit.code() };
                    }
                }
            }
            let finished = job.status != JobStatus::Running;
            let from = cursor.min(job.chunks.len());
            (
                job.status.clone(),
                job.chunks[from..].to_vec(),
                job.chunks.len(),
                finished,
            )
        };
        if finished {
            if let Some(job) = self.jobs.get(job_id) {
                let outcome = match &status {
                    JobStatus::Exited { code } => format!("exited:{code:?}"),
                    JobStatus::Killed => "killed".to_string(),
                    JobStatus::TimedOut => "timed_out".to_string(),
                    JobStatus::Running => "running".to_string(),
                };
                let command = job.command.clone();
                // Catat sekali: tandai dengan mengosongkan command sesudahnya.
                if !command.is_empty() {
                    let _ = self
                        .audit
                        .record(Some(&agent_id), "exec.run", &command, &outcome);
                    if let Some(job) = self.jobs.get_mut(job_id) {
                        job.command.clear();
                    }
                }
            }
        }
        Ok(ExecPoll {
            status,
            chunks,
            cursor: next_cursor,
        })
    }

    pub fn exec_write(&mut self, token: &str, job_id: &str, text: &str) -> HostResult<()> {
        let job = self.job_mut(token, job_id)?;
        match job.stdin.as_mut() {
            Some(stdin) => {
                stdin.write_all(text.as_bytes())?;
                stdin.flush()?;
                Ok(())
            }
            None => Err(HostError::Invalid("stdin closed".into())),
        }
    }

    pub fn exec_kill(&mut self, token: &str, job_id: &str) -> HostResult<()> {
        let agent_id = self.agent_for_session(token)?.id.clone();
        let command = {
            let job = self.job_mut(token, job_id)?;
            if job.status == JobStatus::Running {
                let _ = job.child.kill();
                job.status = JobStatus::Killed;
            }
            std::mem::take(&mut job.command)
        };
        if !command.is_empty() {
            let _ = self
                .audit
                .record(Some(&agent_id), "exec.run", &command, "killed");
        }
        Ok(())
    }

    /// Jalankan sampai selesai (atau timeout) dan kembalikan semua output.
    pub fn exec_run(&mut self, token: &str, req: &ExecRequest) -> HostResult<ExecPoll> {
        let job_id = self.exec_start(token, req)?;
        let mut cursor = 0;
        let mut all = Vec::new();
        loop {
            let poll = self.exec_poll(token, &job_id, cursor)?;
            cursor = poll.cursor;
            all.extend(poll.chunks);
            if poll.status != JobStatus::Running {
                return Ok(ExecPoll {
                    status: poll.status,
                    chunks: all,
                    cursor,
                });
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

// ---------------------------------------------------------------- transport

/// Antarmuka transport: loopback sekarang, tsnet (H3) nanti, policy sama.
pub trait Transport {
    fn serve(&mut self, host: &mut AgentHost) -> std::io::Result<()>;
}

/// JSON-lines di loopback saja. Satu request per baris, batas 1 MiB.
pub struct LoopbackTransport {
    pub listener: TcpListener,
}

impl LoopbackTransport {
    pub fn bind(port: u16) -> std::io::Result<Self> {
        Ok(Self {
            listener: TcpListener::bind(("127.0.0.1", port))?,
        })
    }
}

#[derive(Deserialize)]
struct Request {
    method: String,
    #[serde(default)]
    params: serde_json::Value,
}

pub fn handle_request(host: &mut AgentHost, line: &str) -> String {
    if line.len() > 1024 * 1024 {
        return error_json("request too large");
    }
    let req: Request = match serde_json::from_str(line) {
        Ok(r) => r,
        Err(_) => return error_json("malformed request"),
    };
    let p = &req.params;
    let get = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let result: HostResult<serde_json::Value> = match req.method.as_str() {
        "pairing.complete" => host
            .complete_pairing(get("code"), get("name"), get("public_key"))
            .map(|a| serde_json::json!({"agent_id": a.id, "fingerprint": a.fingerprint()})),
        "auth.challenge" => host
            .auth_challenge(get("agent_id"))
            .map(|nonce| serde_json::json!({"nonce": nonce})),
        "auth.verify" => host
            .auth_verify(get("agent_id"), get("signature"))
            .map(|token| serde_json::json!({"session_token": token})),
        "files.list" => host
            .files_list(get("session_token"), Path::new(get("path")))
            .map(|entries| serde_json::json!({"entries": entries})),
        "files.read" => host
            .files_read(get("session_token"), Path::new(get("path")))
            .map(|bytes| {
                serde_json::json!({
                    "content_base64": base64::engine::general_purpose::STANDARD.encode(bytes)
                })
            }),
        "exec.start" => {
            let req: ExecRequest = serde_json::from_value(p.clone()).unwrap_or_default();
            host.exec_start(get("session_token"), &req)
                .map(|job_id| serde_json::json!({"job_id": job_id}))
        }
        "exec.run" => {
            let req: ExecRequest = serde_json::from_value(p.clone()).unwrap_or_default();
            host.exec_run(get("session_token"), &req)
                .map(|poll| serde_json::to_value(poll).unwrap())
        }
        "exec.poll" => host
            .exec_poll(
                get("session_token"),
                get("job_id"),
                p.get("cursor").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
            )
            .map(|poll| serde_json::to_value(poll).unwrap()),
        "exec.write" => host
            .exec_write(get("session_token"), get("job_id"), get("text"))
            .map(|_| serde_json::json!({"written": true})),
        "exec.kill" => host
            .exec_kill(get("session_token"), get("job_id"))
            .map(|_| serde_json::json!({"killed": true})),
        _ => Err(HostError::Invalid("unknown method".into())),
    };
    match result {
        Ok(value) => serde_json::json!({"ok": true, "result": value}).to_string(),
        Err(e) => error_json(&e.to_string()),
    }
}

fn error_json(message: &str) -> String {
    serde_json::json!({"ok": false, "error": message}).to_string()
}

impl Transport for LoopbackTransport {
    fn serve(&mut self, host: &mut AgentHost) -> std::io::Result<()> {
        for stream in self.listener.incoming() {
            let stream: TcpStream = stream?;
            // Pertahanan berlapis: hanya loopback yang dilayani.
            if !stream.peer_addr()?.ip().is_loopback() {
                continue;
            }
            let mut reader = BufReader::new(stream.try_clone()?);
            let mut writer = stream;
            let mut line = String::new();
            loop {
                line.clear();
                // take() membatasi alokasi: baris tanpa newline tidak bisa
                // menumbuhkan buffer tanpa batas sebelum cek 1 MiB.
                let read = reader.by_ref().take(1024 * 1024 + 2).read_line(&mut line)?;
                if read == 0 {
                    break;
                }
                if line.len() > 1024 * 1024 + 1 {
                    writeln!(writer, "{}", error_json("request too large"))?;
                    break;
                }
                let response = handle_request(host, line.trim());
                writeln!(writer, "{response}")?;
            }
        }
        Ok(())
    }
}

pub const SESSION_TTL: Duration = Duration::from_secs(3600);
