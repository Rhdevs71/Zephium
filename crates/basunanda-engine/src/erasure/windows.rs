//! Restrict engine-owned directories before handing them to WebView2.
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Duration;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    EqualSid, GetSecurityDescriptorControl, GetSecurityDescriptorDacl, GetTokenInformation,
    IsValidSid, TokenOwner, TokenUser, ACL, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED,
    TOKEN_INFORMATION_CLASS, TOKEN_OWNER, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_READ, FILE_SHARE_WRITE, READ_CONTROL, WRITE_DAC,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Bounded retry for a directory still being released by a previous
/// instance (for example WebView2 shutting down while the installer starts
/// the replacement). Validation refusals never retry.
const RESTRICT_ATTEMPTS: usize = 20;
const RESTRICT_RETRY_DELAY: Duration = Duration::from_millis(100);

struct Allocation(HLOCAL);
impl Drop for Allocation {
    fn drop(&mut self) {
        // SAFETY: each guard owns one allocation returned by a LocalAlloc-based API.
        let _ = unsafe { LocalFree(Some(self.0)) };
    }
}

/// A refusal that keeps the failing stage and the raw OS error in its
/// message, plus whether a fresh attempt may succeed once a previous
/// instance finishes releasing the directory.
#[derive(Debug)]
struct RestrictError {
    error: io::Error,
    transient: bool,
}

type RestrictResult<T> = Result<T, RestrictError>;

/// ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION can
/// all be raised while a previous instance still holds the directory during
/// shutdown. Every other code is a settled refusal.
fn is_transient_os_error(code: i32) -> bool {
    matches!(code, 5 | 32 | 33)
}

fn refused(context: &'static str) -> RestrictError {
    RestrictError {
        error: io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("cannot restrict engine directory: {context}"),
        ),
        transient: false,
    }
}

/// Wrap an I/O failure from an open. Only opens may retry, and only for the
/// transient codes above; the original message already carries the raw OS
/// error code.
fn io_refused(context: &'static str, error: io::Error, retryable_stage: bool) -> RestrictError {
    let transient = retryable_stage && error.raw_os_error().is_some_and(is_transient_os_error);
    RestrictError {
        error: io::Error::new(
            error.kind(),
            format!("cannot restrict engine directory: {context}: {error}"),
        ),
        transient,
    }
}

/// Wrap a Win32 failure, preserving its HRESULT and, when it encodes a Win32
/// error, that raw code. Only `SetSecurityInfo` may retry, and only for the
/// transient codes above.
fn win_refused(
    context: &'static str,
    error: windows::core::Error,
    retryable_stage: bool,
) -> RestrictError {
    let hresult = error.code().0 as u32;
    // HRESULT_FROM_WIN32 packs the Win32 code in the low word under facility 7.
    let win32 = ((hresult >> 16) & 0x7ff == 7).then_some((hresult & 0xffff) as i32);
    let transient = retryable_stage && win32.is_some_and(is_transient_os_error);
    let kind = win32.map_or(io::ErrorKind::PermissionDenied, |code| {
        io::Error::from_raw_os_error(code).kind()
    });
    let detail = match win32 {
        Some(code) => format!("{error} (os error {code}, hresult 0x{hresult:08x})"),
        None => format!("{error} (hresult 0x{hresult:08x})"),
    };
    RestrictError {
        error: io::Error::new(
            kind,
            format!("cannot restrict engine directory: {context}: {detail}"),
        ),
        transient,
    }
}

fn with_transient_retry<T>(
    attempts: usize,
    delay: Duration,
    mut operation: impl FnMut() -> RestrictResult<T>,
    mut sleep: impl FnMut(Duration),
) -> RestrictResult<T> {
    let mut attempt = 1;
    loop {
        match operation() {
            Ok(value) => return Ok(value),
            Err(error) if error.transient && attempt < attempts => {
                attempt += 1;
                sleep(delay);
            }
            Err(error) => return Err(error),
        }
    }
}

fn directory(path: &Path, write_acl: bool, context: &'static str) -> RestrictResult<File> {
    let file = OpenOptions::new()
        .access_mode(
            READ_CONTROL.0 | FILE_READ_ATTRIBUTES.0 | if write_acl { WRITE_DAC.0 } else { 0 },
        )
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)
        .map_err(|error| io_refused(context, error, true))?;
    let metadata = file
        .metadata()
        .map_err(|error| io_refused("read engine directory metadata", error, false))?;
    if !super::metadata_is_direct_directory(&metadata) {
        return Err(refused("engine data path is not a direct directory"));
    }
    Ok(file)
}

fn security(file: &File) -> RestrictResult<(Allocation, PSECURITY_DESCRIPTOR, PSID, *mut ACL)> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let mut owner = PSID::default();
    let mut acl = std::ptr::null_mut();
    // SAFETY: live borrowed handle and initialized outputs. The descriptor owns
    // the returned owner and ACL until the allocation guard is dropped.
    unsafe {
        GetSecurityInfo(
            HANDLE(file.as_raw_handle()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            Some(&mut acl),
            None,
            Some(&mut descriptor),
        )
    }
    .ok()
    .map_err(|error| win_refused("read engine directory owner and DACL", error, false))?;
    Ok((Allocation(HLOCAL(descriptor.0)), descriptor, owner, acl))
}

fn matches(
    descriptor: PSECURITY_DESCRIPTOR,
    acl: *mut ACL,
    expected: *mut ACL,
) -> RestrictResult<bool> {
    if acl.is_null() {
        return Ok(false);
    }
    let mut control = 0u16;
    let mut revision = 0;
    // SAFETY: both descriptors and their ACLs came from successful Windows APIs
    // and their allocation guards remain live throughout this comparison.
    unsafe {
        GetSecurityDescriptorControl(descriptor, &mut control, &mut revision)
            .map_err(|error| win_refused("read engine directory DACL control", error, false))?;
        Ok(control & SE_DACL_PROTECTED.0 != 0
            && std::slice::from_raw_parts(acl.cast::<u8>(), usize::from((*acl).AclSize))
                == std::slice::from_raw_parts(
                    expected.cast::<u8>(),
                    usize::from((*expected).AclSize),
                ))
    }
}

/// Reads one token information class into an aligned, bounded buffer that
/// keeps the SIDs it points to alive.
fn token_information(
    token: &OwnedHandle,
    class: TOKEN_INFORMATION_CLASS,
    minimum: usize,
    context: &'static str,
) -> RestrictResult<Vec<usize>> {
    let mut buffer = vec![0usize; 65536 / std::mem::size_of::<usize>()];
    let mut length = 0;
    // SAFETY: live token and aligned writable buffer with the advertised capacity.
    unsafe {
        GetTokenInformation(
            HANDLE(token.as_raw_handle()),
            class,
            Some(buffer.as_mut_ptr().cast()),
            65536,
            &mut length,
        )
    }
    .map_err(|error| win_refused(context, error, false))?;
    if (length as usize) < minimum || length > 65536 {
        return Err(refused(context));
    }
    Ok(buffer)
}

/// The owner must be this user or the token's default owner (elevated
/// administrators create objects owned by BUILTIN\Administrators). A foreign
/// or invalid owner is never adopted or rewritten.
fn owner_is_expected(owner: PSID, user: PSID, default_owner: PSID) -> bool {
    let valid = |candidate: PSID| {
        // SAFETY: Windows supplied the candidate SID; its allocation remains live.
        !candidate.0.is_null() && unsafe { IsValidSid(candidate).as_bool() }
    };
    valid(owner)
        && valid(user)
        && valid(default_owner)
        // SAFETY: all three retained SIDs passed the validation above.
        && unsafe { EqualSid(owner, user).is_ok() || EqualSid(owner, default_owner).is_ok() }
}

/// Verify owner and DACL on an already-open handle. Returns whether the DACL
/// already matches the expected protected DACL exactly.
fn verify(
    file: &File,
    user: PSID,
    default_owner: PSID,
    expected: *mut ACL,
) -> RestrictResult<bool> {
    let (_descriptor_guard, descriptor, owner, acl) = security(file)?;
    if !owner_is_expected(owner, user, default_owner) {
        return Err(refused(
            "engine directory owner is not the current user or default owner",
        ));
    }
    matches(descriptor, acl, expected)
}

#[derive(Debug, PartialEq, Eq)]
enum RestrictOutcome {
    /// Owner and DACL already matched exactly; no SetSecurityInfo was
    /// needed.
    AlreadyRestricted,
    /// The DACL was rewritten and read back exactly.
    Restricted,
}

fn restrict_directory_once(path: &Path) -> RestrictResult<RestrictOutcome> {
    // Pin ancestors without delete sharing before opening the target. Do not
    // follow junctions or change ownership to make an unfamiliar tree usable.
    let ancestors: Vec<_> = path.ancestors().skip(1).collect();
    if ancestors.len() > 128 {
        return Err(refused("engine directory path has too many ancestors"));
    }
    let _pins = ancestors
        .into_iter()
        .rev()
        .map(|ancestor| directory(ancestor, false, "open engine directory ancestor"))
        .collect::<RestrictResult<Vec<_>>>()?;
    // Verify read-only first: an already-restricted profile root must start
    // even while a previous instance still holds handles that would refuse a
    // WRITE_DAC open, so that access is requested only when a change is due.
    let file = directory(path, false, "open engine directory for verification")?;
    let mut token = HANDLE::default();
    // SAFETY: current process pseudo-handle and initialized token output.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|error| win_refused("open current process token", error, false))?;
    // SAFETY: OpenProcessToken transferred unique ownership of this handle.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let user = token_information(
        &token,
        TokenUser,
        std::mem::size_of::<TOKEN_USER>(),
        "read current user SID",
    )?;
    // SAFETY: successful TokenUser query initialized TOKEN_USER in the retained buffer.
    let sid = unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    // Elevated administrators create objects owned by their default owner
    // (often BUILTIN\Administrators), not by their user SID.
    let default = token_information(
        &token,
        TokenOwner,
        std::mem::size_of::<TOKEN_OWNER>(),
        "read default owner SID",
    )?;
    // SAFETY: successful TokenOwner query initialized TOKEN_OWNER in the retained buffer.
    let default_owner = unsafe { (*default.as_ptr().cast::<TOKEN_OWNER>()).Owner };
    let mut text = PWSTR::null();
    // SAFETY: retained token SID and initialized LocalAlloc string output.
    unsafe { ConvertSidToStringSidW(sid, &mut text) }
        .map_err(|error| win_refused("format current user SID", error, false))?;
    let _text = Allocation(HLOCAL(text.0.cast()));
    // SAFETY: ConvertSidToStringSidW returns a terminated SID string.
    let sid_text = unsafe { text.to_string() }.map_err(|_| refused("format current user SID"))?;
    let sddl: Vec<_> = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{sid_text})")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut desired = PSECURITY_DESCRIPTOR::default();
    // SAFETY: terminated SDDL from a native SID and initialized descriptor output.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            SDDL_REVISION_1,
            &mut desired,
            None,
        )
    }
    .map_err(|error| win_refused("build expected engine directory DACL", error, false))?;
    let _desired = Allocation(HLOCAL(desired.0));
    let mut present = false.into();
    let mut defaulted = false.into();
    let mut expected = std::ptr::null_mut();
    // SAFETY: retained descriptor and initialized outputs into that descriptor.
    unsafe { GetSecurityDescriptorDacl(desired, &mut present, &mut expected, &mut defaulted) }
        .map_err(|error| win_refused("build expected engine directory DACL", error, false))?;
    if !present.as_bool() || expected.is_null() {
        return Err(refused("build expected engine directory DACL"));
    }
    if verify(&file, sid, default_owner, expected)? {
        return Ok(RestrictOutcome::AlreadyRestricted);
    }
    // A change is due. The read-only handle stays open without delete
    // sharing, pinning the exact directory while the WRITE_DAC handle opens;
    // owner and DACL are then re-verified on that handle before any write,
    // so a directory another instance just restricted needs no rewrite.
    let write_file = directory(path, true, "open engine directory for DACL update")?;
    if verify(&write_file, sid, default_owner, expected)? {
        return Ok(RestrictOutcome::AlreadyRestricted);
    }
    // SAFETY: exact pinned directory opened with WRITE_DAC. Only its DACL is
    // changed; Windows propagates inheritable ACEs to inheriting descendants.
    // Explicit/protected child ACLs remain runtime-owned, not silently reset.
    unsafe {
        SetSecurityInfo(
            HANDLE(write_file.as_raw_handle()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(expected),
            None,
        )
    }
    .ok()
    .map_err(|error| win_refused("set engine directory DACL", error, true))?;
    if !verify(&write_file, sid, default_owner, expected)? {
        return Err(refused(
            "engine directory DACL readback does not match the expected DACL",
        ));
    }
    Ok(RestrictOutcome::Restricted)
}

pub(super) fn restrict_directory(path: &Path) -> io::Result<()> {
    // Each attempt re-pins the ancestors and re-verifies owner, reparse
    // state and DACL from scratch; only transient open/SetSecurityInfo
    // failures retry, bounded, so startup cannot hang on a settled refusal.
    with_transient_retry(
        RESTRICT_ATTEMPTS,
        RESTRICT_RETRY_DELAY,
        || restrict_directory_once(path),
        std::thread::sleep,
    )
    .map(|_| ())
    .map_err(|error| error.error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn transient_classifier_covers_only_sharing_lock_and_access_denied() {
        for code in [5, 32, 33] {
            assert!(is_transient_os_error(code), "os error {code}");
        }
        for code in [2, 3, 87, 112, 183, 303] {
            assert!(!is_transient_os_error(code), "os error {code}");
        }
    }

    #[test]
    fn transient_open_failures_retry_with_fresh_attempts_until_success() {
        let attempts = Cell::new(0);
        let sleeps = Cell::new(0);
        let outcome = with_transient_retry(
            RESTRICT_ATTEMPTS,
            RESTRICT_RETRY_DELAY,
            || {
                attempts.set(attempts.get() + 1);
                if attempts.get() <= 2 {
                    Err(io_refused(
                        "open engine directory for verification",
                        io::Error::from_raw_os_error(32),
                        true,
                    ))
                } else {
                    Ok(RestrictOutcome::AlreadyRestricted)
                }
            },
            |delay| {
                assert_eq!(delay, RESTRICT_RETRY_DELAY);
                sleeps.set(sleeps.get() + 1);
            },
        )
        .unwrap();
        assert_eq!(outcome, RestrictOutcome::AlreadyRestricted);
        assert_eq!(attempts.get(), 3);
        assert_eq!(sleeps.get(), 2);
    }

    #[test]
    fn settled_refusals_never_retry_and_transient_retries_are_bounded() {
        // A validation refusal is final even though its kind is PermissionDenied.
        let attempts = Cell::new(0);
        let error = with_transient_retry::<()>(
            RESTRICT_ATTEMPTS,
            RESTRICT_RETRY_DELAY,
            || {
                attempts.set(attempts.get() + 1);
                Err(refused(
                    "engine directory owner is not the current user or default owner",
                ))
            },
            |_| panic!("settled refusals must not wait"),
        )
        .unwrap_err();
        assert_eq!(attempts.get(), 1);
        assert!(error
            .error
            .to_string()
            .contains("cannot restrict engine directory: engine directory owner"));

        // A non-transient open error is final and keeps its raw OS code.
        let attempts = Cell::new(0);
        let error = with_transient_retry::<()>(
            RESTRICT_ATTEMPTS,
            RESTRICT_RETRY_DELAY,
            || {
                attempts.set(attempts.get() + 1);
                Err(io_refused(
                    "open engine directory for verification",
                    io::Error::from_raw_os_error(2),
                    true,
                ))
            },
            |_| panic!("non-transient errors must not wait"),
        )
        .unwrap_err();
        assert_eq!(attempts.get(), 1);
        assert!(error.error.to_string().contains("os error 2"));

        // A transient error that never clears stops at the bound and keeps
        // the stage and raw OS code for the startup detail.
        let attempts = Cell::new(0);
        let error = with_transient_retry::<()>(
            RESTRICT_ATTEMPTS,
            RESTRICT_RETRY_DELAY,
            || {
                attempts.set(attempts.get() + 1);
                Err(io_refused(
                    "open engine directory for DACL update",
                    io::Error::from_raw_os_error(5),
                    true,
                ))
            },
            |_| {},
        )
        .unwrap_err();
        assert_eq!(attempts.get(), RESTRICT_ATTEMPTS);
        let message = error.error.to_string();
        assert!(message.contains("open engine directory for DACL update"));
        assert!(message.contains("os error 5"));
    }

    #[test]
    fn foreign_or_invalid_owner_is_refused() {
        use windows::Win32::Security::Authorization::ConvertStringSidToSidW;

        fn sid(text: &str) -> (Allocation, PSID) {
            let wide: Vec<_> = text.encode_utf16().chain(Some(0)).collect();
            let mut sid = PSID::default();
            // SAFETY: terminated SID string and initialized LocalAlloc output.
            unsafe { ConvertStringSidToSidW(PCWSTR(wide.as_ptr()), &mut sid) }.unwrap();
            (Allocation(HLOCAL(sid.0)), sid)
        }
        // LocalService user, NetworkService default owner, SYSTEM foreigner:
        // distinct well-known SIDs regardless of who runs the test.
        let (_user_guard, user) = sid("S-1-5-19");
        let (_default_guard, default_owner) = sid("S-1-5-20");
        let (_foreign_guard, foreign) = sid("S-1-5-18");
        assert!(owner_is_expected(user, user, default_owner));
        assert!(owner_is_expected(default_owner, user, default_owner));
        assert!(!owner_is_expected(foreign, user, default_owner));
        assert!(!owner_is_expected(PSID::default(), user, default_owner));
    }

    #[test]
    fn already_restricted_directory_returns_from_read_only_verification() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profiles");
        std::fs::create_dir(&path).unwrap();
        restrict_directory(&path).unwrap();
        // The read-only verification return must stay ahead of the WRITE_DAC
        // open, so an already-exact profile root cannot fail startup on
        // write access a previous instance still refuses.
        let source = include_str!("windows.rs");
        let once = source.split("fn restrict_directory_once(").nth(1).unwrap();
        let verified = once
            .find("if verify(&file, sid, default_owner, expected)?")
            .unwrap();
        let write_open = once
            .find("directory(path, true, \"open engine directory for DACL update\")")
            .unwrap();
        assert!(verified < write_open);
        assert_eq!(
            restrict_directory_once(&path).unwrap(),
            RestrictOutcome::AlreadyRestricted
        );
        restrict_directory(&path).unwrap();
    }

    #[test]
    fn mismatched_dacl_is_refused_when_write_dac_open_is_denied() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profiles");
        std::fs::create_dir(&path).unwrap();
        restrict_directory(&path).unwrap();
        // Replace only this disposable fixture's DACL with read-only access
        // (generic read for Everyone, owner rights limited to generic read,
        // so the owner's implicit WRITE_DAC is withheld): verification can
        // read owner and DACL, sees the mismatch, and the WRITE_DAC open is
        // denied. The mismatch must be refused with its stage and raw OS
        // code, never silently accepted as restricted.
        let replace = directory(&path, true, "open engine directory for DACL update").unwrap();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: fixed SDDL for the disposable fixture; the descriptor
        // allocation stays live through SetSecurityInfo and is then freed.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                windows::core::w!("D:P(A;OICI;FR;;;OW)(A;OICI;FR;;;WD)"),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
            .unwrap();
            let mut present = false.into();
            let mut defaulted = false.into();
            let mut acl = std::ptr::null_mut();
            GetSecurityDescriptorDacl(descriptor, &mut present, &mut acl, &mut defaulted).unwrap();
            SetSecurityInfo(
                HANDLE(replace.as_raw_handle()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(acl),
                None,
            )
            .ok()
            .unwrap();
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        }
        drop(replace);
        let error = restrict_directory_once(&path).unwrap_err();
        assert!(error.transient);
        let message = error.error.to_string();
        assert!(message.contains("open engine directory for DACL update"));
        assert!(message.contains("os error 5"));
    }
}
