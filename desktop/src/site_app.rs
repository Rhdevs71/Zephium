//! Installing a site as an app: a shortcut that launches Basunanda itself
//! with the site's address as its argument (see `external_links::adopt`),
//! so a click opens the site here, never in the default browser. Windows
//! gets a real `.lnk` on the Desktop and in the Start Menu; where no
//! shortcut can guarantee Basunanda opens it, the answer is an honest
//! `Unsupported` rather than a link file the default browser would claim.

use super::*;

/// What installing a site as an app came to.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, specta::Type, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SiteInstallOutcome {
    // Shortcuts written to the Desktop and the Start Menu.
    Installed,
    // This system has no shortcut that guarantees Basunanda opens it.
    Unsupported,
    // The caller, name or address was not admitted; nothing was written.
    Refused,
    // Admitted, but a shortcut could not be written.
    Failed,
}

/// A shortcut argument stays well inside the command-line budget; a longer
/// address is refused rather than truncated into a different page.
const MAX_SHORTCUT_URL_BYTES: usize = 2048;
/// Titles arrive from the page, so the name is bounded before it is cleaned.
const MAX_NAME_BYTES: usize = 512;
/// The file name a person reads on the Desktop, not the whole page title.
const MAX_NAME_CHARS: usize = 80;

/// The address a shortcut may carry: exactly what a launch argument is
/// admitted as, so the shortcut can never name a page Basunanda would refuse
/// to open from its own command line. The admitted form is quoted as one
/// argument, so it must also hold no quote or control character.
fn admitted_url(raw: &str) -> Option<(String, String)> {
    if raw.len() > MAX_SHORTCUT_URL_BYTES {
        return None;
    }
    let url = basunanda_core::navigation::external_target(raw)?;
    let admitted = url.to_string();
    let host = url.host_str()?.to_string();
    (admitted.len() <= MAX_SHORTCUT_URL_BYTES
        && !admitted
            .chars()
            .any(|character| character == '"' || character.is_control()))
    .then_some((admitted, host))
}

/// One argument, quoted: the address reaches the next launch whole, spaces
/// and all, as the single target `external_links::adopt` admits.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn quoted_argument(url: &str) -> String {
    format!("\"{url}\"")
}

/// Names Windows reserves for devices, with or without an extension.
fn reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    matches!(
        stem.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// The shortcut's file name from the page title: no path separators or other
/// characters a file name cannot hold, no trailing dots or spaces, bounded,
/// and never empty — a title that cleans away to nothing falls back to the
/// site's host, so the shortcut still says where it goes.
fn shortcut_name(raw: &str, host: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
            {
                ' '
            } else {
                character
            }
        })
        .collect();
    let mut name: String = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_NAME_CHARS)
        .collect();
    name = name.trim().trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() || name.chars().all(|character| character == '.') {
        name = host
            .strip_prefix("www.")
            .unwrap_or(host)
            .chars()
            .take(MAX_NAME_CHARS)
            .collect();
    }
    if reserved_name(&name) {
        name.push_str(" app");
    }
    name
}

/// Installs the page in front as an app: Desktop and Start Menu shortcuts
/// on Windows, an honest refusal elsewhere. Only the main window may ask,
/// and only for an admitted http(s) address under a cleaned name.
#[tauri::command]
#[specta::specta]
pub(crate) fn site_install_app(
    caller: WebviewWindow,
    name: String,
    url: String,
) -> SiteInstallOutcome {
    if !authorize(&caller, CallerPolicy::Main, "site_install_app") || name.len() > MAX_NAME_BYTES {
        return SiteInstallOutcome::Refused;
    }
    let Some((url, host)) = admitted_url(&url) else {
        return SiteInstallOutcome::Refused;
    };
    // The host names the shortcut when the title cannot.
    let name = shortcut_name(&name, &host);
    #[cfg(target_os = "windows")]
    {
        if windows::install(&name, &url) {
            SiteInstallOutcome::Installed
        } else {
            SiteInstallOutcome::Failed
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = name;
        let _ = url;
        SiteInstallOutcome::Unsupported
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::quoted_argument;
    use ::windows::core::{Interface, PCWSTR};
    use ::windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use ::windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use ::windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink,
        KF_FLAG_DEFAULT,
    };
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    /// A known folder for this user: the Desktop, or the Start Menu's
    /// Programs folder where installed apps are listed.
    fn known_folder(id: &::windows::core::GUID) -> Option<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        // SAFETY: the returned string is CoTaskMem-owned, read before it is
        // freed, as in `platform::windows::open_startup_log`.
        unsafe {
            let folder = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let path = PathBuf::from(std::ffi::OsString::from_wide(folder.as_wide()));
            CoTaskMemFree(Some(folder.0.cast()));
            Some(path)
        }
    }

    /// One `.lnk`: Basunanda itself as the target, the site's address as its
    /// single quoted argument, and Basunanda's own icon. Saving over an
    /// existing shortcut of the same name is a reinstall, not an error.
    fn write_link(link: &Path, exe: &Path, name: &str, url: &str) -> bool {
        let exe_wide = wide(exe.as_os_str());
        let arguments = wide(OsStr::new(&quoted_argument(url)));
        let description = wide(OsStr::new(name));
        let working = exe.parent().map(|parent| wide(parent.as_os_str()));
        let link_wide = wide(link.as_os_str());
        // SAFETY: every pointer comes from a live NUL-terminated buffer
        // above; the COM objects are released by dropping them, before the
        // caller uninitializes COM.
        unsafe {
            let Ok(shell_link) =
                CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
            else {
                return false;
            };
            let set = shell_link
                .SetPath(PCWSTR(exe_wide.as_ptr()))
                .and_then(|()| shell_link.SetArguments(PCWSTR(arguments.as_ptr())))
                .and_then(|()| shell_link.SetIconLocation(PCWSTR(exe_wide.as_ptr()), 0))
                .and_then(|()| shell_link.SetDescription(PCWSTR(description.as_ptr())));
            if set.is_err() {
                return false;
            }
            if let Some(working) = &working {
                if shell_link
                    .SetWorkingDirectory(PCWSTR(working.as_ptr()))
                    .is_err()
                {
                    return false;
                }
            }
            let Ok(persist) = shell_link.cast::<IPersistFile>() else {
                return false;
            };
            persist.Save(PCWSTR(link_wide.as_ptr()), true).is_ok()
        }
    }

    /// Both shortcuts or a failure the person hears about; one written and
    /// one refused is never reported as installed.
    pub(super) fn install(name: &str, url: &str) -> bool {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let (Some(desktop), Some(programs)) = (
            known_folder(&FOLDERID_Desktop),
            known_folder(&FOLDERID_Programs),
        ) else {
            return false;
        };
        if std::fs::create_dir_all(&programs).is_err() {
            return false;
        }
        let file = format!("{name}.lnk");
        // SAFETY: paired with the CoUninitialize below when this call
        // initialized COM; a thread already in another apartment keeps its
        // own, and the shell link works in either.
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if initialized.is_err() && initialized != RPC_E_CHANGED_MODE {
            return false;
        }
        let desktop_written = write_link(&desktop.join(&file), &exe, name, url);
        let programs_written = write_link(&programs.join(&file), &exe, name, url);
        if initialized.is_ok() {
            // SAFETY: pairs the successful CoInitializeEx above; both link
            // objects were dropped inside `write_link`.
            unsafe { CoUninitialize() };
        }
        desktop_written && programs_written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_http_and_https_addresses_are_admitted() {
        assert_eq!(
            admitted_url("https://www.youtube.com/watch?v=abc"),
            Some((
                "https://www.youtube.com/watch?v=abc".into(),
                "www.youtube.com".into()
            ))
        );
        assert_eq!(
            admitted_url("http://example.com/"),
            Some(("http://example.com/".into(), "example.com".into()))
        );
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "about:blank",
            "basunanda://settings",
            "https://user:secret@example.com/",
            "https://",
            "not a url",
            "",
        ] {
            assert_eq!(admitted_url(refused), None, "{refused}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MAX_SHORTCUT_URL_BYTES));
        assert_eq!(admitted_url(&long), None);
    }

    #[test]
    fn the_address_is_one_quoted_argument() {
        assert_eq!(
            quoted_argument("https://example.com/a b?x=1&y=2"),
            "\"https://example.com/a b?x=1&y=2\""
        );
        // Admission percent-encodes what quoting could not carry, so the
        // admitted form never holds a quote of its own.
        let (admitted, _) = admitted_url("https://example.com/\" onmouseover=\"x").unwrap();
        assert!(!admitted.contains('"'), "{admitted}");
        assert_eq!(quoted_argument(&admitted), format!("\"{admitted}\""));
    }

    #[test]
    fn names_are_cleaned_for_a_file_name() {
        assert_eq!(shortcut_name("YouTube", "youtube.com"), "YouTube");
        assert_eq!(
            shortcut_name("  A/B\\C:D*E?F\"G<H>I|J  ", "example.com"),
            "A B C D E F G H I J"
        );
        assert_eq!(
            shortcut_name("line\nbreak\ttab", "example.com"),
            "line break tab"
        );
        assert_eq!(
            shortcut_name("Trailing dots...", "example.com"),
            "Trailing dots"
        );
        assert_eq!(shortcut_name("..\\..\\evil", "example.com"), ".. .. evil");
        let long = "x".repeat(200);
        assert_eq!(
            shortcut_name(&long, "example.com").chars().count(),
            MAX_NAME_CHARS
        );
    }

    #[test]
    fn an_uncleanable_title_falls_back_to_the_host() {
        assert_eq!(shortcut_name("", "www.youtube.com"), "youtube.com");
        assert_eq!(shortcut_name("///", "example.com"), "example.com");
        assert_eq!(shortcut_name("...", "example.com"), "example.com");
        assert_eq!(shortcut_name("   ", "example.com"), "example.com");
    }

    #[test]
    fn reserved_device_names_are_not_file_names() {
        assert_eq!(shortcut_name("CON", "example.com"), "CON app");
        assert_eq!(shortcut_name("nul.txt", "example.com"), "nul.txt app");
        assert_eq!(shortcut_name("COM1", "example.com"), "COM1 app");
        assert_eq!(shortcut_name("Console", "example.com"), "Console");
    }
}
