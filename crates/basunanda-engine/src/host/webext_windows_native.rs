//! Native messaging on Windows: discovery of the desktop companions
//! extensions talk to (download managers, password managers), through the
//! registry registrations those applications already made for Chrome and
//! other Chromium browsers. Basunanda registers nothing of its own and never
//! writes these keys; it reads the same manifest paths Chrome would, then
//! `basunanda_webext::native_host` decides which registration admits the
//! extension and owns the process.

use std::collections::HashMap;
use std::path::PathBuf;

use basunanda_webext::native_host::{HostError, HostEvent, NativeHost};
use serde_json::Value;

/// Sessions one extension may hold at once, as on macOS.
pub(super) const MAX_NATIVE_SESSIONS: usize = 8;
/// A one-off message whose host never answers ends here instead of
/// pinning its session forever. Ports have no deadline.
pub(super) const SEND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SessionKind {
    Send,
    Port,
}

pub(super) struct NativeSession {
    pub(super) host: NativeHost,
    pub(super) kind: SessionKind,
}

/// The native sessions of one installed extension, plus whether its
/// reviewed grant admits external hosts at all.
pub(super) struct NativeSessions {
    pub(super) allowed: bool,
    pub(super) sessions: HashMap<u64, NativeSession>,
}

impl NativeSessions {
    pub(super) fn new(allowed: bool) -> Self {
        Self {
            allowed,
            sessions: HashMap::new(),
        }
    }

    pub(super) fn close_all(&mut self) {
        for (_, session) in self.sessions.drain() {
            session.host.close();
        }
    }
}

/// Browsers whose registrations desktop applications maintain. The user
/// hive is read before the machine hive, and each browser's 32-bit view
/// before its 64-bit view, as Chrome queries them.
const BROWSER_KEYS: &[&str] = &[
    r"SOFTWARE\Google\Chrome\NativeMessagingHosts",
    r"SOFTWARE\Microsoft\Edge\NativeMessagingHosts",
    r"SOFTWARE\Chromium\NativeMessagingHosts",
    r"SOFTWARE\BraveSoftware\Brave-Browser\NativeMessagingHosts",
    r"SOFTWARE\Vivaldi\NativeMessagingHosts",
];

/// Manifest paths registered for `host`, in lookup order. An invalid host
/// name never reaches the registry.
pub(super) fn candidate_manifests(host: &str) -> Vec<PathBuf> {
    if !basunanda_webext::native_host::valid_host_name(host) {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    for hive in [Hive::CurrentUser, Hive::LocalMachine] {
        for browser in BROWSER_KEYS {
            for view in [View::Wow32, View::Wow64] {
                if let Some(path) = read_registered_manifest(hive, browser, host, view) {
                    let path = PathBuf::from(path);
                    if !candidates.contains(&path) {
                        candidates.push(path);
                    }
                }
            }
        }
    }
    candidates
}

#[derive(Clone, Copy)]
enum Hive {
    CurrentUser,
    LocalMachine,
}

#[derive(Clone, Copy)]
enum View {
    Wow32,
    Wow64,
}

fn read_registered_manifest(hive: Hive, browser: &str, host: &str, view: View) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY,
        RRF_SUBKEY_WOW6464KEY,
    };

    let key: Vec<u16> = format!(r"{browser}\{host}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let root = match hive {
        Hive::CurrentUser => HKEY_CURRENT_USER,
        Hive::LocalMachine => HKEY_LOCAL_MACHINE,
    };
    let flags = RRF_RT_REG_SZ
        | match view {
            View::Wow32 => RRF_SUBKEY_WOW6432KEY,
            View::Wow64 => RRF_SUBKEY_WOW6464KEY,
        };
    // Manifest paths are short; the bound only refuses a hostile value.
    let mut buffer = vec![0u16; 4096];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: key is NUL-terminated and outlives the call; buffer and size
    // describe the same live allocation; a null value name reads the key's
    // default value, which is where registrations put the manifest path.
    let status = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR::null(),
            flags,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
    let path = String::from_utf16(&buffer[..length]).ok()?;
    (!path.trim().is_empty()).then_some(path)
}

/// Resolves and starts the host `host` for `extension`, or explains the
/// refusal in Chrome's words. Grant admission is the caller's check; this
/// is discovery plus process start only.
pub(super) fn open_host(
    host: &str,
    extension: &str,
    on_event: impl Fn(HostEvent) + Send + 'static,
) -> Result<NativeHost, HostError> {
    let candidates = candidate_manifests(host);
    let path = basunanda_webext::native_host::resolve_host(&candidates, host, extension)?;
    NativeHost::spawn(&path, extension, on_event).map_err(|_| HostError::Exited)
}

/// The reply payload the host page forwards to the worker for one event.
/// `None` keeps a port session open without a message to deliver.
pub(super) fn reply_for(id: u64, kind: SessionKind, event: &HostEvent) -> Option<Value> {
    match event {
        HostEvent::Message(message) => Some(serde_json::json!({
            "id": id,
            "message": message,
            "closed": kind == SessionKind::Send,
        })),
        HostEvent::Closed(error) => Some(serde_json::json!({
            "id": id,
            "error": error
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| HostError::Exited.to_string()),
            "closed": true,
        })),
    }
}
