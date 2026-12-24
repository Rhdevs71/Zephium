//! Native messaging hosts: desktop applications an extension talks to over
//! stdio, speaking Chrome's protocol of length-prefixed JSON frames.
//!
//! Discovery is platform work (registry keys on Windows, manifest
//! directories on macOS); this module owns what every platform must agree
//! on: which registrations admit an extension, how frames are bounded, and
//! how a host process is started and stopped. A host is never started
//! through a shell, and closing a session kills and reaps its process.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use serde_json::Value;

/// Chrome's limit for one message from a host.
pub const MAX_FROM_HOST: usize = 1024 * 1024;
/// Relay limit for one message to a host. Chrome allows far more, but the
/// Windows relay crosses two bounded IPC hops; download-manager payloads
/// (URL, referrer, cookies, user agent) stay well inside this.
pub const MAX_TO_HOST: usize = 1024 * 1024;
const MAX_MANIFEST: u64 = 64 * 1024;
const MAX_QUEUED_FRAMES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    InvalidName,
    NotFound,
    Forbidden,
    Exited,
    TooLarge,
    InvalidJson,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Worded as Chrome words these, so extension error handling that
        // matches on the message keeps working.
        f.write_str(match self {
            Self::InvalidName => "Invalid native messaging host name specified.",
            Self::NotFound => "Specified native messaging host not found.",
            Self::Forbidden => "Access to the specified native messaging host is forbidden.",
            Self::Exited => "Native host has exited.",
            Self::TooLarge => "Native host sent a message that exceeded the maximum allowed size.",
            Self::InvalidJson => "Native host sent a message that is not valid JSON.",
        })
    }
}

impl std::error::Error for HostError {}

/// Chrome's rule: lowercase letters, digits, underscores and single dots
/// between them. It also keeps the name out of paths and registry keys it
/// does not belong in.
pub fn valid_host_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        })
}

/// The first registered manifest in `candidates` that admits `extension`,
/// resolved to the host executable. A registration that names the host but
/// does not admit this extension is `Forbidden`, not `NotFound`, matching
/// Chrome; a malformed registration is skipped, never trusted.
pub fn resolve_host(
    candidates: &[PathBuf],
    host: &str,
    extension: &str,
) -> Result<PathBuf, HostError> {
    if !valid_host_name(host) {
        return Err(HostError::InvalidName);
    }
    let origin = format!("chrome-extension://{extension}/");
    let mut forbidden = false;
    for manifest_path in candidates {
        let Some(manifest) = read_manifest(manifest_path) else {
            continue;
        };
        if manifest.get("name").and_then(Value::as_str) != Some(host)
            || manifest.get("type").and_then(Value::as_str) != Some("stdio")
        {
            continue;
        }
        let Some(path) = manifest.get("path").and_then(Value::as_str) else {
            continue;
        };
        // Windows registrations may name the executable relative to the
        // manifest; Chrome resolves it the same way.
        let path = if Path::new(path).is_absolute() {
            PathBuf::from(path)
        } else {
            match manifest_path.parent() {
                Some(directory) => directory.join(path),
                None => continue,
            }
        };
        if !path.is_file() {
            continue;
        }
        let allowed = manifest
            .get("allowed_origins")
            .and_then(Value::as_array)
            .is_some_and(|origins| origins.iter().any(|entry| entry.as_str() == Some(&origin)));
        if allowed {
            return Ok(path);
        }
        forbidden = true;
    }
    Err(if forbidden {
        HostError::Forbidden
    } else {
        HostError::NotFound
    })
}

fn read_manifest(path: &Path) -> Option<Value> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// One event from a running host.
#[derive(Debug, Clone, PartialEq)]
pub enum HostEvent {
    Message(Value),
    /// The host ended, cleanly (`None`) or with a protocol failure.
    Closed(Option<HostError>),
}

/// A running native messaging host. Dropping it closes the session: the
/// process is killed and reaped by its custody thread, never left behind.
pub struct NativeHost {
    sender: mpsc::SyncSender<Vec<u8>>,
    closed: Arc<AtomicBool>,
    stop: mpsc::SyncSender<()>,
}

impl NativeHost {
    /// Starts `path` for `extension`, delivering host events to `on_event`
    /// from the reader thread. The extension origin is the sole argument,
    /// as Chrome passes it; no shell interprets the path.
    pub fn spawn(
        path: &Path,
        extension: &str,
        on_event: impl Fn(HostEvent) + Send + 'static,
    ) -> io::Result<Self> {
        let mut command = Command::new(path);
        command
            .arg(format!("chrome-extension://{extension}/"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(directory) = path.parent() {
            command.current_dir(directory);
        }
        let mut child = command.spawn()?;
        let (Some(mut input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other(
                "the host's standard streams are unavailable",
            ));
        };
        let closed = Arc::new(AtomicBool::new(false));
        let (stop, stopped) = mpsc::sync_channel::<()>(1);
        let (sender, receiver) = mpsc::sync_channel::<Vec<u8>>(MAX_QUEUED_FRAMES);

        // Custody: owns the child so a blocked pipe writer can never keep
        // the process alive past its session.
        let custody_closed = closed.clone();
        std::thread::Builder::new()
            .name("basunanda-native-host-custody".into())
            .spawn(move || {
                let _ = stopped.recv();
                let _ = child.kill();
                let _ = child.wait();
                custody_closed.store(true, Ordering::Release);
            })?;

        let writer_stop = stop.clone();
        let writer_closed = closed.clone();
        std::thread::Builder::new()
            .name("basunanda-native-host-writer".into())
            .spawn(move || {
                for frame in receiver {
                    let written = input
                        .write_all(&(frame.len() as u32).to_ne_bytes())
                        .and_then(|()| input.write_all(&frame))
                        .and_then(|()| input.flush());
                    if written.is_err() {
                        break;
                    }
                }
                drop(input);
                writer_closed.store(true, Ordering::Release);
                let _ = writer_stop.try_send(());
            })?;

        let reader_stop = stop.clone();
        let reader_closed = closed.clone();
        std::thread::Builder::new()
            .name("basunanda-native-host-reader".into())
            .spawn(move || {
                let error = loop {
                    match read_frame(&mut output) {
                        Ok(Some(message)) => on_event(HostEvent::Message(message)),
                        Ok(None) => break None,
                        Err(error) => break Some(error),
                    }
                };
                reader_closed.store(true, Ordering::Release);
                let _ = reader_stop.try_send(());
                on_event(HostEvent::Closed(error));
            })?;

        Ok(Self {
            sender,
            closed,
            stop,
        })
    }

    /// Queues one message for the host. Refused once the session is closed,
    /// the frame is oversized, or the host is not draining its pipe.
    pub fn send(&self, message: &Value) -> Result<(), HostError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(HostError::Exited);
        }
        let frame = serde_json::to_vec(message).map_err(|_| HostError::InvalidJson)?;
        if frame.len() > MAX_TO_HOST {
            return Err(HostError::TooLarge);
        }
        self.sender.try_send(frame).map_err(|_| {
            self.close();
            HostError::Exited
        })
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        let _ = self.stop.try_send(());
    }
}

impl Drop for NativeHost {
    fn drop(&mut self) {
        self.close();
    }
}

/// Reads one length-prefixed JSON frame; `None` at a clean end of stream.
pub fn read_frame(stream: &mut impl Read) -> Result<Option<Value>, HostError> {
    let mut length = [0u8; 4];
    match stream.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(_) => return Err(HostError::Exited),
    }
    let length = u32::from_ne_bytes(length) as usize;
    if length > MAX_FROM_HOST {
        return Err(HostError::TooLarge);
    }
    let mut body = vec![0u8; length];
    stream
        .read_exact(&mut body)
        .map_err(|_| HostError::Exited)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|_| HostError::InvalidJson)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const EXTENSION: &str = "aeblfdkhhhdcdjpifhhbdiojplfjncoa";

    fn register(dir: &Path, file: &str, manifest: Value) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(file);
        std::fs::write(&path, manifest.to_string()).unwrap();
        path
    }

    #[test]
    fn host_names_follow_chrome_rules() {
        assert!(valid_host_name("com.misterdownloadmanager.host"));
        assert!(valid_host_name("com.1password.1password"));
        for name in [
            "", ".com", "com.", "com..x", "Com.x", "../etc", "a/b", "a-b",
        ] {
            assert!(!valid_host_name(name), "{name}");
        }
    }

    #[test]
    fn resolution_admits_only_listed_origins_and_resolves_relative_paths() {
        let temp = tempfile::tempdir().unwrap();
        let host = temp.path().join("host.exe");
        std::fs::write(&host, "").unwrap();
        let origin = format!("chrome-extension://{EXTENSION}/");
        let other = register(
            temp.path(),
            "other.json",
            json!({"name":"com.example.host","type":"stdio","path":"host.exe",
                "allowed_origins":["chrome-extension://otherotherotherotherotherotherot/"]}),
        );
        let mine = register(
            temp.path(),
            "mine.json",
            json!({"name":"com.example.host","type":"stdio","path":"host.exe",
                "allowed_origins":[origin]}),
        );
        assert_eq!(
            resolve_host(&[other.clone(), mine], "com.example.host", EXTENSION),
            Ok(host)
        );
        assert_eq!(
            resolve_host(&[other], "com.example.host", EXTENSION),
            Err(HostError::Forbidden)
        );
        assert_eq!(
            resolve_host(&[], "com.example.host", EXTENSION),
            Err(HostError::NotFound)
        );
        assert_eq!(
            resolve_host(&[], "../escape", EXTENSION),
            Err(HostError::InvalidName)
        );
    }

    #[test]
    fn malformed_registrations_are_skipped_not_trusted() {
        let temp = tempfile::tempdir().unwrap();
        let origin = format!("chrome-extension://{EXTENSION}/");
        for (file, manifest) in [
            (
                "wrong-name.json",
                json!({"name":"com.other.host","type":"stdio","path":"host.exe","allowed_origins":[origin]}),
            ),
            (
                "wrong-type.json",
                json!({"name":"com.example.host","type":"tcp","path":"host.exe","allowed_origins":[origin]}),
            ),
            (
                "missing-binary.json",
                json!({"name":"com.example.host","type":"stdio","path":"gone.exe","allowed_origins":[origin]}),
            ),
            (
                "no-origins.json",
                json!({"name":"com.example.host","type":"stdio","path":"host.exe"}),
            ),
        ] {
            let path = register(temp.path(), file, manifest);
            assert_eq!(
                resolve_host(&[path], "com.example.host", EXTENSION),
                Err(HostError::NotFound),
                "{file}"
            );
        }
    }

    #[test]
    fn frames_are_length_prefixed_json_within_limits() {
        let mut stream = Vec::new();
        for message in [json!({"url": "https://example.com/f.zip"}), json!("text")] {
            let body = serde_json::to_vec(&message).unwrap();
            stream.extend((body.len() as u32).to_ne_bytes());
            stream.extend(body);
        }
        let mut reader = stream.as_slice();
        assert_eq!(
            read_frame(&mut reader),
            Ok(Some(json!({"url": "https://example.com/f.zip"})))
        );
        assert_eq!(read_frame(&mut reader), Ok(Some(json!("text"))));
        assert_eq!(read_frame(&mut reader), Ok(None));

        let oversized = ((MAX_FROM_HOST + 1) as u32).to_ne_bytes();
        assert_eq!(
            read_frame(&mut oversized.as_slice()),
            Err(HostError::TooLarge)
        );
        let invalid = [&3u32.to_ne_bytes()[..], b"{x}"].concat();
        assert_eq!(
            read_frame(&mut invalid.as_slice()),
            Err(HostError::InvalidJson)
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_spawned_host_round_trips_and_closes_with_its_session() {
        // A script that execs /bin/cat echoes frames back verbatim and
        // ignores the origin argument, standing in for a desktop companion.
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let script = temp.path().join("host");
        std::fs::write(&script, "#!/bin/sh\nexec /bin/cat\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
        let (sender, receiver) = mpsc::channel();
        let host = NativeHost::spawn(&script, EXTENSION, move |event| {
            let _ = sender.send(event);
        })
        .unwrap();
        host.send(&json!({"url": "https://example.com/f.zip"}))
            .unwrap();
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap(),
            HostEvent::Message(json!({"url": "https://example.com/f.zip"}))
        );
        drop(host);
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap(),
            HostEvent::Closed(None)
        );
    }
}
