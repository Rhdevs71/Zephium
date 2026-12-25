//! Pure window layout in top-left logical coordinates. Chrome and content tile
//! without overlap, so the two webviews never contend for the cursor, except
//! while the sidebar is hidden: then the page takes the window and the chrome
//! keeps the column's width beneath it, ready to come over it.

use crate::geometry::{Rect, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Sidebar,
    /// Classic tab strip across the top, address row beneath it, page below.
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub sidebar_width: f64,
    pub padding: f64,
    pub gap: f64,
    /// Optional reserved title band. Native overlay controls reserve no space.
    pub caption: f64,
    /// The column is put away until the pointer asks for it.
    pub sidebar_hidden: bool,
    /// The column lives on the window's right; geometry mirrors.
    pub sidebar_right: bool,
    /// Height of the top tab strip in `Mode::Top`.
    pub top_height: f64,
    /// Floating-window margin: chrome and content both stand this far in
    /// from every window edge. Zero is the ordinary edge-to-edge window.
    pub inset: f64,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            sidebar_width: 240.0,
            padding: 8.0,
            gap: 8.0,
            caption: 0.0,
            sidebar_hidden: false,
            sidebar_right: false,
            top_height: TOP_STRIP_HEIGHT,
            inset: 0.0,
        }
    }
}

/// The sidebar's admitted width range, spanning the compact rail through the
/// widest expanded column.
///
/// This is the single authority. It used to be restated in the shell actor and
/// again in the privileged IPC guard, which let the rail pass the boundary
/// check and then get silently widened back by the actor, so the chrome and
/// the content region disagreed about where the sidebar ended.
pub const MIN_SIDEBAR_WIDTH: f64 = 56.0;
pub const MAX_SIDEBAR_WIDTH: f64 = 460.0;

pub fn clamp_sidebar_width(width: f64) -> f64 {
    if !width.is_finite() {
        return MIN_SIDEBAR_WIDTH;
    }
    width.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH)
}

/// The top tab strip's height: tab row plus address row. The frame draws
/// the strip at this height (`--top-strip-height` in identity.css).
pub const TOP_STRIP_HEIGHT: f64 = 104.0;

/// The floating-window margin range the settings slider admits.
pub const MAX_WINDOW_INSET: f64 = 64.0;

pub fn clamp_window_inset(inset: f64) -> f64 {
    if !inset.is_finite() {
        return 0.0;
    }
    inset.clamp(0.0, MAX_WINDOW_INSET)
}

/// The inset a window can actually host, so a large margin on a small
/// window still leaves a page.
fn effective_inset(window: Size, m: Metrics) -> f64 {
    clamp_window_inset(m.inset)
        .min((window.width / 2.0).max(0.0))
        .min((window.height / 2.0).max(0.0))
}

fn strip_height(m: Metrics) -> f64 {
    if m.top_height.is_finite() {
        m.top_height.clamp(48.0, 200.0)
    } else {
        TOP_STRIP_HEIGHT
    }
}

/// The Work browser pane never shrinks below a usable page; the frame around
/// it is drawn by chrome from the applied rect, so clamping is safe here.
pub const MIN_WORK_PANE_WIDTH: f64 = 480.0;
pub const MIN_WORK_PANE_HEIGHT: f64 = 320.0;

/// Fits a requested Work pane rect into the window. `None` when the request
/// is not finite or the window cannot host the minimum pane.
pub fn clamp_work_pane_rect(window: Size, rect: Rect) -> Option<Rect> {
    if ![
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        window.width,
        window.height,
    ]
    .iter()
    .all(|value| value.is_finite())
        || window.width < MIN_WORK_PANE_WIDTH
        || window.height < MIN_WORK_PANE_HEIGHT
    {
        return None;
    }
    let width = rect.width.clamp(MIN_WORK_PANE_WIDTH, window.width);
    let height = rect.height.clamp(MIN_WORK_PANE_HEIGHT, window.height);
    Some(Rect::new(
        rect.x.clamp(0.0, window.width - width),
        rect.y.clamp(0.0, window.height - height),
        width,
        height,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub chrome: Rect,
    // None on an empty tab: chrome fills the inner area and renders the NTP.
    pub content: Option<Rect>,
}

/// How far past the column a hidden sidebar's chrome reaches, so the shadow
/// it casts over the page while it is shown is not cut off.
pub const HIDDEN_SHADOW_REACH: f64 = 64.0;

/// The gap a hidden sidebar's card keeps from the window's left, top and
/// bottom, and the padding it keeps inside its own edge.
pub const HIDDEN_CARD_INSET: f64 = 8.0;

/// How far from the window's left the card ends, given the width of the
/// chrome a hidden sidebar keeps beneath the page: the column and its
/// gutter, the shadow's reach, and the card's padding beyond the column.
pub fn hidden_card_edge(chrome_width: f64) -> f64 {
    (chrome_width - HIDDEN_SHADOW_REACH + 2.0 * HIDDEN_CARD_INSET).max(0.0)
}

/// Where a hidden sidebar's card stands while it is over the page: the column
/// with the inset all round it, as the frame draws it. In top mode the card
/// is the tab strip itself, across the top.
pub fn hidden_card(window: Size, mode: Mode, m: Metrics) -> Rect {
    let inset = HIDDEN_CARD_INSET;
    let outer = effective_inset(window, m);
    if mode == Mode::Top {
        return Rect::new(
            outer + inset,
            outer + inset,
            (window.width - 2.0 * outer - 2.0 * inset).max(0.0),
            strip_height(m).min((window.height - 2.0 * outer - 2.0 * inset).max(0.0)),
        );
    }
    let width = (m.sidebar_width + 2.0 * inset).min((window.width - 2.0 * outer - inset).max(0.0));
    Rect::new(
        if m.sidebar_right {
            (window.width - outer - inset - width).max(0.0)
        } else {
            outer + inset
        },
        outer + inset,
        width,
        (window.height - 2.0 * outer - 2.0 * inset).max(0.0),
    )
}

pub fn compute(window: Size, mode: Mode, m: Metrics, content_present: bool) -> Layout {
    if !content_present {
        return Layout {
            chrome: Rect::new(0.0, 0.0, window.width, window.height),
            content: None,
        };
    }
    match mode {
        Mode::Sidebar => sidebar(window, m, content_present),
        Mode::Top => top(window, m),
    }
}

/// Chrome is anchored at the window's corner and draws the gutter around the
/// column itself, so its origin is the same in every shape and only its width
/// changes. Moving the origin between shapes made the whole column jump for
/// the frames between native moving the view and the frame repadding it.
fn sidebar(win: Size, m: Metrics, _content_present: bool) -> Layout {
    let p = m.padding;
    let i = effective_inset(win, m);
    let inner_h = win.height - 2.0 * i - 2.0 * p;

    // Hidden, the column keeps its width beneath the page, so it can come
    // over it without laying out again, and the page starts at the gutter.
    let chrome_width = if m.sidebar_hidden {
        (p + m.sidebar_width + HIDDEN_SHADOW_REACH).min((win.width - 2.0 * i).max(0.0))
    } else {
        p + m.sidebar_width
    };
    let chrome_x = if m.sidebar_right {
        (win.width - i - chrome_width).max(0.0)
    } else {
        i
    };
    let chrome = Rect::new(chrome_x, i, chrome_width, (win.height - 2.0 * i).max(0.0));
    // Hidden, the page is edge to edge inside the floating margin alone:
    // no gutter remains where the column used to stand.
    if m.sidebar_hidden {
        return Layout {
            chrome,
            content: Some(Rect::new(
                i,
                i,
                (win.width - 2.0 * i).max(0.0),
                (win.height - 2.0 * i).max(0.0),
            )),
        };
    }
    let content = if m.sidebar_right {
        let right = win.width - i - p - m.sidebar_width - m.gap;
        Rect::new(
            i + p,
            i + p + m.caption,
            (right - i - p).max(0.0),
            (inner_h - m.caption).max(0.0),
        )
    } else {
        let content_x = i + p + m.sidebar_width + m.gap;
        Rect::new(
            content_x,
            i + p + m.caption,
            (win.width - i - p - content_x).max(0.0),
            (inner_h - m.caption).max(0.0),
        )
    };
    Layout {
        chrome,
        content: Some(content),
    }
}

/// The classic strip: chrome owns the full width at the top, the page starts
/// beneath it. Hidden, the strip waits beneath the page at the same height,
/// ready to come over it as a card; the page takes the whole window.
fn top(win: Size, m: Metrics) -> Layout {
    let p = m.padding;
    let i = effective_inset(win, m);
    let strip = strip_height(m);
    let chrome = Rect::new(i, i, (win.width - 2.0 * i).max(0.0), strip);
    let content = if m.sidebar_hidden {
        // Edge to edge inside the floating margin alone, as in sidebar mode.
        Rect::new(
            i,
            i,
            (win.width - 2.0 * i).max(0.0),
            (win.height - 2.0 * i).max(0.0),
        )
    } else {
        let content_y = i + strip + m.gap;
        Rect::new(
            i + p,
            content_y,
            (win.width - 2.0 * i - 2.0 * p).max(0.0),
            (win.height - i - p - content_y).max(0.0),
        )
    };
    Layout {
        chrome,
        content: Some(content),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_right_sidebar_mirrors_chrome_and_content() {
        let win = Size::new(1200.0, 800.0);
        let m = Metrics {
            sidebar_right: true,
            ..Metrics::default()
        };
        let layout = compute(win, Mode::Sidebar, m, true);
        assert_eq!(layout.chrome.x, 1200.0 - 8.0 - 240.0);
        let content = layout.content.unwrap();
        assert_eq!(content.x, 8.0);
        assert_eq!(content.x + content.width, 1200.0 - 8.0 - 240.0 - 8.0);
        let card = hidden_card(win, Mode::Sidebar, m);
        assert_eq!(card.x + card.width, 1200.0 - 8.0);
    }

    use super::*;

    #[test]
    fn the_sidebar_clamp_admits_the_rail_and_rejects_nonsense() {
        assert_eq!(clamp_sidebar_width(MIN_SIDEBAR_WIDTH), MIN_SIDEBAR_WIDTH);
        assert_eq!(clamp_sidebar_width(MAX_SIDEBAR_WIDTH), MAX_SIDEBAR_WIDTH);
        assert_eq!(clamp_sidebar_width(0.0), MIN_SIDEBAR_WIDTH);
        assert_eq!(clamp_sidebar_width(10_000.0), MAX_SIDEBAR_WIDTH);
        assert_eq!(clamp_sidebar_width(f64::NAN), MIN_SIDEBAR_WIDTH);
        assert_eq!(clamp_sidebar_width(240.0), 240.0);
    }

    const M: Metrics = Metrics {
        sidebar_width: 240.0,
        padding: 8.0,
        gap: 8.0,
        caption: 0.0,
        sidebar_hidden: false,
        sidebar_right: false,
        top_height: TOP_STRIP_HEIGHT,
        inset: 0.0,
    };

    #[test]
    fn a_hidden_sidebar_gives_the_page_the_window_and_waits_beneath_it() {
        let m = Metrics {
            sidebar_hidden: true,
            ..M
        };
        let l = compute(Size::new(1200.0, 800.0), Mode::Sidebar, m, true);
        assert_eq!(l.content, Some(Rect::new(0.0, 0.0, 1200.0, 800.0)));
        assert_eq!(
            l.chrome,
            Rect::new(0.0, 0.0, 248.0 + HIDDEN_SHADOW_REACH, 800.0)
        );
        // Without a page there is nothing to hide beneath.
        let empty = compute(Size::new(1200.0, 800.0), Mode::Sidebar, m, false);
        assert_eq!(empty.chrome, Rect::new(0.0, 0.0, 1200.0, 800.0));
    }

    #[test]
    fn the_hidden_card_is_the_column_with_its_inset_and_stays_in_the_window() {
        assert_eq!(
            hidden_card(Size::new(1200.0, 800.0), Mode::Sidebar, M),
            Rect::new(8.0, 8.0, 256.0, 784.0)
        );
        assert_eq!(
            hidden_card(Size::new(200.0, 100.0), Mode::Sidebar, M),
            Rect::new(8.0, 8.0, 192.0, 84.0)
        );
        // The chrome beneath a hidden 240 column is 8 + 240 + reach wide.
        let chrome = compute(
            Size::new(1200.0, 800.0),
            Mode::Sidebar,
            Metrics {
                sidebar_hidden: true,
                ..M
            },
            true,
        )
        .chrome;
        let card = hidden_card(Size::new(1200.0, 800.0), Mode::Sidebar, M);
        assert_eq!(hidden_card_edge(chrome.width), card.x + card.width);
        let tiny = hidden_card(Size::new(4.0, 4.0), Mode::Sidebar, M);
        assert_eq!((tiny.width, tiny.height), (0.0, 0.0));
    }

    #[test]
    fn a_title_band_lowers_the_page_and_leaves_the_sidebar_full_height() {
        let m = Metrics { caption: 32.0, ..M };
        let l = compute(Size::new(1200.0, 800.0), Mode::Sidebar, m, true);
        assert_eq!(l.chrome, Rect::new(0.0, 0.0, 248.0, 800.0));
        assert_eq!(l.content, Some(Rect::new(256.0, 40.0, 936.0, 752.0)));
    }

    #[test]
    fn native_overlay_controls_reserve_no_page_space() {
        let l = compute(
            Size::new(1200.0, 800.0),
            Mode::Sidebar,
            Metrics::default(),
            true,
        );
        assert_eq!(l.content, Some(Rect::new(256.0, 8.0, 936.0, 784.0)));
    }

    #[test]
    fn sidebar_with_content_tiles_without_overlap() {
        let l = compute(Size::new(1200.0, 800.0), Mode::Sidebar, M, true);
        assert_eq!(l.chrome, Rect::new(0.0, 0.0, 248.0, 800.0));
        let content = l.content.unwrap();
        assert_eq!(content, Rect::new(256.0, 8.0, 936.0, 784.0));
        // chrome right edge + gap == content left edge: no overlap.
        assert_eq!(l.chrome.x + l.chrome.width + M.gap, content.x);
    }

    #[test]
    fn empty_tab_lets_chrome_fill_the_window() {
        let l = compute(Size::new(1200.0, 800.0), Mode::Sidebar, M, false);
        assert_eq!(l.chrome, Rect::new(0.0, 0.0, 1200.0, 800.0));
        assert!(l.content.is_none());
    }

    #[test]
    fn the_chrome_origin_is_the_same_in_every_shape() {
        let window = Size::new(1200.0, 800.0);
        let with_page = compute(window, Mode::Sidebar, M, true).chrome;
        let without = compute(window, Mode::Sidebar, M, false).chrome;
        assert_eq!((with_page.x, with_page.y), (without.x, without.y));
    }

    #[test]
    fn work_pane_rect_is_fitted_into_the_window_or_refused() {
        let window = Size::new(1200.0, 800.0);
        assert_eq!(
            clamp_work_pane_rect(window, Rect::new(100.0, 80.0, 700.0, 500.0)),
            Some(Rect::new(100.0, 80.0, 700.0, 500.0))
        );
        assert_eq!(
            clamp_work_pane_rect(window, Rect::new(900.0, 700.0, 100.0, 100.0)),
            Some(Rect::new(720.0, 480.0, 480.0, 320.0))
        );
        assert_eq!(
            clamp_work_pane_rect(window, Rect::new(-50.0, -50.0, 5000.0, 5000.0)),
            Some(Rect::new(0.0, 0.0, 1200.0, 800.0))
        );
        assert_eq!(
            clamp_work_pane_rect(window, Rect::new(f64::NAN, 0.0, 600.0, 400.0)),
            None
        );
        assert_eq!(
            clamp_work_pane_rect(Size::new(400.0, 300.0), Rect::new(0.0, 0.0, 600.0, 400.0)),
            None
        );
    }

    #[test]
    fn a_top_strip_owns_the_top_and_the_page_starts_beneath_it() {
        let win = Size::new(1200.0, 800.0);
        let l = compute(win, Mode::Top, M, true);
        assert_eq!(l.chrome, Rect::new(0.0, 0.0, 1200.0, TOP_STRIP_HEIGHT));
        let content = l.content.unwrap();
        assert_eq!(content.x, 8.0);
        assert_eq!(content.y, TOP_STRIP_HEIGHT + M.gap);
        assert_eq!(content.y + content.height, 800.0 - 8.0);
        // Hidden, the page takes the window and the strip waits beneath it.
        let hidden = Metrics {
            sidebar_hidden: true,
            ..M
        };
        let l = compute(win, Mode::Top, hidden, true);
        assert_eq!(l.content, Some(Rect::new(0.0, 0.0, 1200.0, 800.0)));
        assert_eq!(l.chrome.height, TOP_STRIP_HEIGHT);
        let card = hidden_card(win, Mode::Top, hidden);
        assert_eq!(card, Rect::new(8.0, 8.0, 1184.0, TOP_STRIP_HEIGHT));
    }

    #[test]
    fn a_floating_inset_stands_chrome_and_page_in_from_every_edge() {
        let win = Size::new(1200.0, 800.0);
        for inset in [0.0, 34.0, 64.0] {
            let m = Metrics { inset, ..M };
            let l = compute(win, Mode::Sidebar, m, true);
            assert_eq!(l.chrome.x, inset);
            assert_eq!(l.chrome.y, inset);
            let content = l.content.unwrap();
            assert_eq!(content.x, inset + 256.0);
            assert_eq!(content.x + content.width, 1200.0 - inset - 8.0);
            assert_eq!(content.y + content.height, 800.0 - inset - 8.0);
            let right = compute(
                win,
                Mode::Sidebar,
                Metrics {
                    sidebar_right: true,
                    ..m
                },
                true,
            );
            assert_eq!(right.chrome.x + right.chrome.width, 1200.0 - inset);
            assert_eq!(right.content.unwrap().x, inset + 8.0);
            let top = compute(win, Mode::Top, m, true);
            assert_eq!(top.chrome.x, inset);
            assert_eq!(top.content.unwrap().y, inset + TOP_STRIP_HEIGHT + M.gap);
        }
        assert_eq!(clamp_window_inset(-1.0), 0.0);
        assert_eq!(clamp_window_inset(64.0), 64.0);
        assert_eq!(clamp_window_inset(500.0), MAX_WINDOW_INSET);
        assert_eq!(clamp_window_inset(f64::NAN), 0.0);
    }

    #[test]
    fn degenerate_window_clamps_to_nonnegative() {
        let l = compute(Size::new(10.0, 10.0), Mode::Sidebar, M, true);
        let content = l.content.unwrap();
        assert!(content.width >= 0.0 && content.height >= 0.0);
        assert!(l.chrome.height >= 0.0);
    }
}
