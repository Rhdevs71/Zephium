//! Whether a site may save files to this computer. The person may let one
//! download through, allow the site, or always allow it; only the last two
//! are kept per profile and site. A download nobody clicked is confirmed
//! unless the site is always allowed.

use super::PageOrigin;

/// Sites one profile keeps a download decision for.
pub const MAX_DOWNLOAD_SITES: usize = 512;

/// How long a download waits for the person before it is cancelled.
pub const DOWNLOAD_PERMISSION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// A download decision kept for one site. `Allow` lets clicked downloads
/// through and still asks about one nobody clicked; `AlwaysAllow` lets
/// every download through, clicked or not. A one-time answer is never kept,
/// so it has no variant here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadSiteDecision {
    Allow,
    AlwaysAllow,
    Block,
}

/// What one site may do with downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadGate {
    /// Saved without asking.
    Open,
    /// The person is asked first.
    Ask,
    /// Refused without asking.
    Refuse,
}

/// The gate for one download. `clicked` is false only when the engine
/// reports that nobody clicked; a platform that cannot tell passes true,
/// so only an always-allowed site skips the question there by decision,
/// never by a guessed click.
pub const fn download_gate(
    remembered: Option<DownloadSiteDecision>,
    clicked: bool,
) -> DownloadGate {
    match (remembered, clicked) {
        (Some(DownloadSiteDecision::Block), _) => DownloadGate::Refuse,
        (Some(DownloadSiteDecision::AlwaysAllow), _) => DownloadGate::Open,
        (Some(DownloadSiteDecision::Allow), true) => DownloadGate::Open,
        _ => DownloadGate::Ask,
    }
}

/// Whether the person's Allow lets a held download go on. A site blocked
/// since the card was shown stays blocked, and an answer after the wait is
/// over counts as Not now.
pub const fn download_answer_allows(
    allow: bool,
    remembered: Option<DownloadSiteDecision>,
    expired: bool,
) -> bool {
    allow && !expired && !matches!(remembered, Some(DownloadSiteDecision::Block))
}

/// A download the person is asked about, under the address field of the tab
/// it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadPermissionPrompt {
    /// Per-tab, never zero.
    pub request: u32,
    /// The site the tab shows; the decision is kept for it.
    pub site: PageOrigin,
    /// The suggested file name, already made safe.
    pub filename: String,
    /// The site is allowed but not always; only this download is asked
    /// about. An always-allowed site is never asked.
    pub allowed: bool,
    /// The engine reports that nobody clicked anything that downloads.
    pub unclicked: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_always_allow_opens_an_unclicked_download() {
        use DownloadSiteDecision::{Allow, AlwaysAllow, Block};
        assert_eq!(download_gate(Some(Block), true), DownloadGate::Refuse);
        assert_eq!(download_gate(Some(Block), false), DownloadGate::Refuse);
        assert_eq!(download_gate(Some(Allow), true), DownloadGate::Open);
        assert_eq!(download_gate(Some(Allow), false), DownloadGate::Ask);
        assert_eq!(download_gate(Some(AlwaysAllow), true), DownloadGate::Open);
        assert_eq!(download_gate(Some(AlwaysAllow), false), DownloadGate::Open);
        assert_eq!(download_gate(None, true), DownloadGate::Ask);
        assert_eq!(download_gate(None, false), DownloadGate::Ask);
    }

    #[test]
    fn an_allow_is_refused_for_a_site_blocked_since_or_after_the_wait() {
        use DownloadSiteDecision::{Allow, AlwaysAllow, Block};
        assert!(download_answer_allows(true, None, false));
        assert!(download_answer_allows(true, Some(Allow), false));
        assert!(download_answer_allows(true, Some(AlwaysAllow), false));
        assert!(!download_answer_allows(true, Some(Block), false));
        assert!(!download_answer_allows(true, None, true));
        assert!(!download_answer_allows(false, Some(AlwaysAllow), false));
    }
}
