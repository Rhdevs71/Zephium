//! Basunanda's own filter rules, compiled after every catalog's lists where
//! requests carry their page. They are reviewed code shipped with the app,
//! never fetched.

use crate::sha256::Sha256;
use crate::{CompileTarget, FilterSource, SourceFormat, SourceId};

/// Reserved: no catalog source may use it.
pub(crate) const ID: &str = "basunanda";
#[cfg(not(feature = "qa-test-hosts"))]
const RULES: &str = include_str!("basunanda_rules.txt");
#[cfg(feature = "qa-test-hosts")]
const RULES: &str = concat!(
    include_str!("basunanda_rules.txt"),
    "||blocked-ads.test^$document\n"
);
/// Protection QA builds only: judged as uBlock Origin's badware list is. The
/// plain rule gives the matcher a request rule, which every policy needs.
#[cfg(feature = "qa-test-hosts")]
pub(crate) const QA_BADWARE_RULES: &str =
    "||blocked-badware.test^$document\n||blocked-badware.test^\n";

const AGGRESSIVE_RULES: &str = include_str!("basunanda_aggressive_rules.txt");

/// The aggressive-only layer: reviewed Basunanda rules that compile beside
/// the standard policy and are enabled per view only in Aggressive mode.
/// Unlike `source`, this list does add blocks; Standard never sees it.
pub(crate) fn aggressive_source() -> FilterSource {
    FilterSource::new(
        SourceId::new("basunanda-aggressive").expect("the aggressive source ID is valid"),
        SourceFormat::Standard,
        AGGRESSIVE_RULES.to_owned(),
    )
    .basunanda_rules()
}

pub(crate) fn source() -> FilterSource {
    FilterSource::new(
        SourceId::new(ID).expect("the built-in source ID is valid"),
        SourceFormat::Standard,
        RULES.to_owned(),
    )
    .basunanda_rules()
}

/// Whether these rules compile for `target`. They are per-site exceptions,
/// so they need requests that carry their page: WebKit's always do, and the
/// runtime matcher's do when it judges them against the view's main document.
/// A runtime matcher without that would apply them on every site.
pub(crate) const fn applies_to(target: CompileTarget) -> bool {
    match target {
        CompileTarget::WebKit => true,
        CompileTarget::Runtime => cfg!(feature = "runtime-exact"),
    }
}

/// Physical lines and candidate rules, as the compiler counts them.
pub(crate) fn line_counts() -> (usize, usize) {
    crate::compiler::line_counts(SourceFormat::Standard, RULES)
}

pub(crate) const fn byte_len() -> usize {
    RULES.len()
}

/// Changes whenever the rules do, so compiled artifacts made without them are
/// not reused.
pub(crate) fn fingerprint() -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(b"basunanda-builtin-rules-v1");
    digest.update(RULES);
    digest.update(AGGRESSIVE_RULES);
    #[cfg(feature = "qa-test-hosts")]
    digest.update(QA_BADWARE_RULES);
    digest.finalize()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "qa-test-hosts"))]
    #[test]
    fn shipped_rules_name_no_qa_test_host() {
        assert!(!super::RULES.contains(".test^"));
        assert!(!super::AGGRESSIVE_RULES.contains(".test^"));
    }

    #[cfg(all(feature = "runtime", feature = "webkit"))]
    #[test]
    fn aggressive_layer_compiles_whole_for_both_targets() {
        for target in [crate::CompileTarget::Runtime, crate::CompileTarget::WebKit] {
            let rules = crate::Compiler::default()
                .compile(target, vec![super::aggressive_source()])
                .expect("the aggressive layer must compile");
            let report = rules.report();
            assert_eq!(
                report.accepted_rules(),
                report.candidate_rules(),
                "every aggressive rule must be accepted for {target:?}"
            );
            assert!(report.accepted_rules() >= 70);
            assert!(
                report.native_blocking_rule_entries() <= report.accepted_rules(),
                "the layer must adapt to a policy for {target:?}: {} entries from {} rules",
                report.native_blocking_rule_entries(),
                report.accepted_rules()
            );
        }
    }

    #[test]
    fn aggressive_layer_leaves_core_login_and_video_hosts_alone() {
        for host in [
            "redirector.googlevideo.com",
            "connect.facebook.net",
            "graph.facebook.com",
            "graph.instagram.com",
            "i.instagram.com",
            "clientstream.launchdarkly.com",
        ] {
            assert!(
                !super::AGGRESSIVE_RULES
                    .lines()
                    .any(|line| line.starts_with("||") && line.contains(host)),
                "{host} must stay reachable"
            );
        }
    }
}
