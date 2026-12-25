//! Page-translation provider call, run in the host instead of the frame.
//!
//! The privileged chrome CSP is fail-closed (`connect-src ipc:` only), so a
//! frame `fetch` to the translation provider is blocked by construction —
//! that is why accepting the translate offer always landed in the error
//! state. The request therefore runs here, behind the same Main-only
//! authorization as `translate_page`, and the frame only ever receives
//! bounded result text. Nothing is sent before the person accepts the
//! offer in the bar: the frame calls this command only from that
//! acceptance, with segments collected after it.
//!
//! Provider: MyMemory's free anonymous endpoint, no API key. The anonymous
//! tier is rate-limited per day; quota and provider errors surface as a
//! failed command (the bar's error state), never as warning text applied
//! to the page as if it were a translation.
use std::sync::OnceLock;
use std::time::Duration;
use tauri::WebviewWindow;

use crate::{authorize, CallerPolicy};

const MAX_SEGMENTS: usize = 200;
const MAX_SEGMENT_CHARS: usize = 480;
const MAX_TOTAL_CHARS: usize = 20_000;
const MAX_TRANSLATION_CHARS: usize = 1_000;
/// Parallel provider requests per batch. Sequential per-segment requests
/// made a full page take minutes; unbounded parallelism would hammer the
/// free tier and trip its rate limit sooner.
const BATCH: usize = 8;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();

fn client() -> Option<&'static reqwest::Client> {
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .ok()
        })
        .as_ref()
}

/// A primary language subtag only ("en", "id", "pt"); the frame reduces
/// BCP 47 tags before calling, and anything else is refused so the
/// langpair can never smuggle extra query parameters.
fn valid_language(tag: &str) -> bool {
    (2..=3).contains(&tag.len()) && tag.bytes().all(|b| b.is_ascii_lowercase())
}

fn admitted(segments: &[basunanda_ipc::TranslateSegmentView], from: &str, to: &str) -> bool {
    valid_language(from)
        && valid_language(to)
        && from != to
        && !segments.is_empty()
        && segments.len() <= MAX_SEGMENTS
        && segments
            .iter()
            .all(|s| s.id as usize <= MAX_SEGMENTS && s.text.chars().count() <= MAX_SEGMENT_CHARS)
        && segments
            .iter()
            .map(|s| s.text.chars().count())
            .sum::<usize>()
            <= MAX_TOTAL_CHARS
}

/// The translated text of one provider payload, or `None` when the
/// provider reported an error. MyMemory answers quota exhaustion with
/// HTTP 200, `responseStatus: "403"` and the warning inside
/// `translatedText`; treating that as a translation would paint the
/// warning over the page, so the status decides, not the text.
fn translated_text(payload: &serde_json::Value) -> Option<String> {
    let status = payload.get("responseStatus")?;
    let ok = status.as_u64() == Some(200) || status.as_str() == Some("200");
    if !ok {
        return None;
    }
    let text = payload
        .get("responseData")?
        .get("translatedText")?
        .as_str()?;
    if text.is_empty() || text.chars().count() > MAX_TRANSLATION_CHARS {
        return None;
    }
    Some(text.to_owned())
}

/// Percent-encode one query value. The desktop reqwest build carries no
/// `query` feature, so the provider URL is assembled here; everything
/// outside the RFC 3986 unreserved set is encoded, which keeps segment
/// text from ever smuggling extra parameters.
fn query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

async fn translate_one(
    client: &reqwest::Client,
    segment: &basunanda_ipc::TranslateSegmentView,
    langpair: &str,
) -> Option<basunanda_ipc::TranslateEntry> {
    let url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair={}",
        query_value(&segment.text),
        query_value(langpair)
    );
    let response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    // Bounded read: a translation payload is a few KB; anything larger is
    // not a provider answer we should parse or trust.
    let bytes = response.bytes().await.ok()?;
    if bytes.len() > 65_536 {
        return None;
    }
    let payload: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    Some(basunanda_ipc::TranslateEntry {
        id: segment.id,
        text: translated_text(&payload)?,
    })
}

/// Translates collected segments after explicit acceptance in the bar.
/// Returns `None` on any provider failure so the frame shows its error
/// state instead of applying a partial or warning-text translation.
#[tauri::command]
#[specta::specta]
pub(crate) async fn translate_segments(
    caller: WebviewWindow,
    segments: Vec<basunanda_ipc::TranslateSegmentView>,
    from: String,
    to: String,
) -> Result<Option<Vec<basunanda_ipc::TranslateEntry>>, ()> {
    if !authorize(&caller, CallerPolicy::Main, "translate_segments")
        || !admitted(&segments, &from, &to)
    {
        return Ok(None);
    }
    let Some(client) = client() else {
        return Ok(None);
    };
    let langpair = format!("{from}|{to}");
    let mut entries = Vec::with_capacity(segments.len());
    for batch in segments.chunks(BATCH) {
        let mut pending = Vec::with_capacity(batch.len());
        for segment in batch {
            let client = client.clone();
            let segment = segment.clone();
            let langpair = langpair.clone();
            pending.push(tauri::async_runtime::spawn(async move {
                translate_one(&client, &segment, &langpair).await
            }));
        }
        for task in pending {
            match task.await {
                Ok(Some(entry)) => entries.push(entry),
                // One failed segment fails the whole translation: a page
                // half in each language with no explanation is worse than
                // the bar's honest error state.
                _ => return Ok(None),
            }
        }
    }
    Ok(Some(entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(id: u32, text: &str) -> basunanda_ipc::TranslateSegmentView {
        basunanda_ipc::TranslateSegmentView {
            id,
            text: text.to_owned(),
        }
    }

    #[test]
    fn admission_bounds_segments_and_languages() {
        assert!(admitted(&[segment(0, "Hello")], "en", "id"));
        assert!(!admitted(&[], "en", "id"));
        assert!(!admitted(&[segment(0, "Hello")], "en", "en"));
        assert!(!admitted(&[segment(0, "Hello")], "en|id", "id"));
        assert!(!admitted(&[segment(0, "Hello")], "EN", "id"));
        assert!(!admitted(
            &[segment(0, &"x".repeat(MAX_SEGMENT_CHARS + 1))],
            "en",
            "id"
        ));
        let many: Vec<_> = (0..=MAX_SEGMENTS as u32)
            .map(|id| segment(id, "x"))
            .collect();
        assert!(!admitted(&many, "en", "id"));
    }

    #[test]
    fn query_values_cannot_smuggle_parameters() {
        assert_eq!(query_value("en|id"), "en%7Cid");
        assert_eq!(query_value("a & b=c?d#e"), "a%20%26%20b%3Dc%3Fd%23e");
        assert_eq!(query_value("halo-dunia_1.0~"), "halo-dunia_1.0~");
        assert_eq!(query_value("café"), "caf%C3%A9");
    }

    #[test]
    fn quota_warning_is_not_a_translation() {
        let quota = serde_json::json!({
            "responseData": { "translatedText": "QUERY LENGTH LIMIT EXCEEDED. MAX ALLOWED QUERY : 500 CHARS" },
            "responseStatus": "403"
        });
        assert_eq!(translated_text(&quota), None);
        let ok = serde_json::json!({
            "responseData": { "translatedText": "Halo" },
            "responseStatus": 200
        });
        assert_eq!(translated_text(&ok).as_deref(), Some("Halo"));
        let ok_str = serde_json::json!({
            "responseData": { "translatedText": "Halo" },
            "responseStatus": "200"
        });
        assert_eq!(translated_text(&ok_str).as_deref(), Some("Halo"));
        assert_eq!(translated_text(&serde_json::json!({})), None);
    }
}
