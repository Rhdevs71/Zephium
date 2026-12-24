//! Host-initiated page translation. Scripts are fixed templates built here;
//! the frame never supplies page-world code, only bounded translation text
//! it received after explicit consent. Results are untrusted document data.

pub const MAX_SEGMENTS: usize = 200;
pub const MAX_SEGMENT_CHARS: usize = 480;
pub const MAX_TRANSLATION_CHARS: usize = 1_000;
pub const MAX_SAMPLE_CHARS: usize = 4_000;

#[derive(Clone, Debug)]
pub enum TranslateRequest {
    /// Read-only language probe: declared tag plus a bounded text sample.
    /// No segment registry is kept and nothing leaves the device.
    Probe,
    /// Collect visible text segments and keep originals for restore.
    Collect,
    Apply {
        entries: Vec<(u32, String)>,
    },
    Restore,
}

#[derive(Clone, Debug, Default)]
pub struct TranslateSegment {
    pub id: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct TranslateResult {
    pub declared: Option<String>,
    pub sample: String,
    pub segments: Vec<TranslateSegment>,
    pub applied: bool,
}

pub struct TranslateCompletion(Option<Box<dyn FnOnce(Option<TranslateResult>) + Send>>);
impl TranslateCompletion {
    pub fn new(done: impl FnOnce(Option<TranslateResult>) + Send + 'static) -> Self {
        Self(Some(Box::new(done)))
    }
    pub fn finish(mut self, result: Option<TranslateResult>) {
        if let Some(done) = self.0.take() {
            done(result);
        }
    }
}
impl Drop for TranslateCompletion {
    fn drop(&mut self) {
        if let Some(done) = self.0.take() {
            done(None);
        }
    }
}

/// Declared language and a bounded text sample. Pages without a `lang`
/// attribute often still declare one in metadata (`og:locale` uses the
/// `en_US` form; the frame reduces it to its primary subtag), and the
/// title/description carry language signal on label-heavy pages whose
/// body text is mostly short noun phrases.
const PROBE_BODY: &str = r#"
  const meta = (selector) => document.querySelector(selector)?.getAttribute("content") || null;
  const declared =
    document.documentElement.lang ||
    meta('meta[http-equiv="content-language" i]') ||
    meta('meta[property="og:locale"]') ||
    null;
  const sample = [document.title, meta('meta[name="description"]'), document.body.innerText]
    .filter(Boolean)
    .join("\n")
    .slice(0, 4000);
  const applied = document.documentElement.dataset.basunandaTranslated === "true";
"#;

const COLLECT_BODY: &str = r#"
  const skip = new Set(["SCRIPT","STYLE","NOSCRIPT","TEXTAREA","INPUT","SELECT","CODE","PRE"]);
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const parent = node.parentElement;
      if (!parent || skip.has(parent.tagName) || parent.isContentEditable) return NodeFilter.FILTER_REJECT;
      return node.nodeValue.trim().length >= 2 ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    }
  });
  const segments = [];
  const nodes = [];
  let node;
  while ((node = walker.nextNode()) && segments.length < 200) {
    segments.push({ id: segments.length, text: node.nodeValue.trim().slice(0, 480) });
    nodes.push(node);
  }
"#;

/// The fixed page-world script for one request. Apply entries are embedded
/// as JSON data, never as code, and are bounded before this is called.
pub fn script(request: &TranslateRequest) -> Option<String> {
    Some(match request {
        TranslateRequest::Probe => format!(
            "(() => {{ if (!document.body) return null; {PROBE_BODY} return JSON.stringify({{ declared, sample, segments: [], applied }}); }})()"
        ),
        TranslateRequest::Collect => format!(
            "(() => {{ if (!document.body) return null; {PROBE_BODY} {COLLECT_BODY} window.__basunandaTranslate = {{ nodes, originals: nodes.map((n) => n.nodeValue) }}; return JSON.stringify({{ declared, sample, segments, applied }}); }})()"
        ),
        TranslateRequest::Apply { entries } => {
            if entries.len() > MAX_SEGMENTS
                || entries.iter().any(|(id, text)| {
                    *id as usize >= MAX_SEGMENTS || text.chars().count() > MAX_TRANSLATION_CHARS
                })
            {
                return None;
            }
            let data = serde_json::to_string(entries).ok()?;
            format!(
                "(() => {{ const state = window.__basunandaTranslate; if (!state) return null; for (const [id, text] of {data}) {{ const node = state.nodes[id]; if (node) node.nodeValue = text; }} document.documentElement.dataset.basunandaTranslated = \"true\"; return JSON.stringify({{ declared: null, sample: \"\", segments: [], applied: true }}); }})()"
            )
        }
        TranslateRequest::Restore => "(() => { const state = window.__basunandaTranslate; if (!state) return null; state.nodes.forEach((node, i) => { node.nodeValue = state.originals[i]; }); delete document.documentElement.dataset.basunandaTranslated; return JSON.stringify({ declared: null, sample: \"\", segments: [], applied: false }); })()".into(),
    })
}

/// Parses and bounds the untrusted JSON string the page returned.
pub fn parse_result(text: &str) -> Option<TranslateResult> {
    if text.len() > 262_144 {
        return None;
    }
    // evaluate_script callbacks hand back the JSON-encoded return value;
    // our script returns a JSON string, so unwrap one layer when present.
    let inner: String = serde_json::from_str(text).unwrap_or_else(|_| text.to_owned());
    let value: serde_json::Value = serde_json::from_str(&inner).ok()?;
    let declared = value
        .get("declared")
        .and_then(|v| v.as_str())
        .filter(|s| s.len() <= 35)
        .map(str::to_owned);
    let sample = value
        .get("sample")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .chars()
        .take(MAX_SAMPLE_CHARS)
        .collect();
    let mut segments = Vec::new();
    for segment in value.get("segments")?.as_array()?.iter().take(MAX_SEGMENTS) {
        let id = segment.get("id")?.as_u64()? as u32;
        let text: String = segment
            .get("text")?
            .as_str()?
            .chars()
            .take(MAX_SEGMENT_CHARS)
            .collect();
        segments.push(TranslateSegment { id, text });
    }
    Some(TranslateResult {
        declared,
        sample,
        segments,
        applied: value
            .get("applied")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_is_bounded_and_data_only() {
        let ok = TranslateRequest::Apply {
            entries: vec![(0, "halo \"dunia\"".into())],
        };
        let generated = script(&ok).unwrap();
        assert!(generated.contains("halo"));
        let too_many = TranslateRequest::Apply {
            entries: (0..201).map(|i| (i, "x".into())).collect(),
        };
        assert!(script(&too_many).is_none());
        let too_long = TranslateRequest::Apply {
            entries: vec![(0, "x".repeat(1_001))],
        };
        assert!(script(&too_long).is_none());
    }

    #[test]
    fn probe_reads_declared_language_fallbacks_without_collecting() {
        let generated = script(&TranslateRequest::Probe).unwrap();
        assert!(generated.contains("og:locale"));
        assert!(generated.contains("content-language"));
        // A probe keeps no segment registry and collects nothing.
        assert!(!generated.contains("__basunandaTranslate"));
        assert!(!generated.contains("createTreeWalker"));
    }

    #[test]
    fn result_parsing_bounds_untrusted_data() {
        let raw = serde_json::json!({
            "declared": "en",
            "sample": "hello world this is a sample",
            "segments": [{ "id": 0, "text": "hello" }],
            "applied": false
        })
        .to_string();
        let wrapped = serde_json::to_string(&raw).unwrap();
        let parsed = parse_result(&wrapped).unwrap();
        assert_eq!(parsed.declared.as_deref(), Some("en"));
        assert_eq!(parsed.segments.len(), 1);
        assert!(parse_result("not json").is_none());
        assert!(parse_result(&"x".repeat(262_145)).is_none());
    }
}
