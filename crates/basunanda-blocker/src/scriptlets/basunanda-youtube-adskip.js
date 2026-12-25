// Basunanda's own scriptlet, run only from Basunanda's built-in rules: the
// emergency ad-skip behind the player marker. It stays inert until the
// marker scriptlet arms it by setting
// `__basunanda_youtube_adskip_armed_v1__`, which happens only after every
// marker has held twice and the host-refresh wait has run out, just before
// the video is asked for unmarked. A server-stitched ad can then play in
// the same stream; while the player's ad class is on, the video is muted
// and sped up and the skip button is clicked as soon as it can be, and the
// viewer's own mute and rate are restored exactly when the ad ends. This
// shortens an ad to a flash; it cannot remove a server-stitched one. The
// ad class, the skip button's selector and the rate are arguments, so a
// YouTube change is a rule edit, not a code change. See docs/adblock.md.
function basunandaYoutubeAdskip(adClass, skipSelector, rate) {
    const ad = String(adClass ?? '');
    const selector = String(skipSelector ?? '');
    const speed = Number(rate);
    if (!/^[A-Za-z0-9_-]+$/.test(ad) || selector === '' || /[{};]/.test(selector)
        || !Number.isFinite(speed) || speed < 1 || speed > 16) {
        return;
    }
    let handling = false;
    let saved;
    let clicked;
    const restore = () => {
        if (!handling) {
            return;
        }
        handling = false;
        clicked = undefined;
        if (saved !== undefined) {
            try {
                saved.video.muted = saved.muted;
            } catch (e) {}
            try {
                saved.video.playbackRate = saved.rate;
            } catch (e) {}
            saved = undefined;
        }
    };
    const sample = () => {
        // Armed only by the marker scriptlet's fallback; until then this
        // reads one flag and touches nothing, so the normal marked path
        // never sees it act.
        if (globalThis.__basunanda_youtube_adskip_armed_v1__ !== true
            || !location.pathname.startsWith('/watch')) {
            restore();
            return;
        }
        const player = document.getElementById('movie_player');
        if (player === null) {
            return;
        }
        let showing = false;
        try {
            showing = player.classList?.contains(ad) === true;
        } catch (e) {}
        if (!showing) {
            restore();
            return;
        }
        if (!handling) {
            handling = true;
            let video;
            try {
                video = player.querySelector?.('video') ?? undefined;
            } catch (e) {}
            if (video !== undefined && video !== null) {
                saved = { video, muted: video.muted === true, rate: Number(video.playbackRate) || 1 };
                try {
                    video.muted = true;
                } catch (e) {}
                try {
                    video.playbackRate = speed;
                } catch (e) {}
            }
        }
        let skip;
        try {
            skip = player.querySelector?.(selector) ?? document.querySelector?.(selector);
        } catch (e) {}
        if (skip !== undefined && skip !== null && skip !== clicked
            && skip.disabled !== true
            && skip.getAttribute?.('aria-disabled') !== 'true') {
            clicked = skip;
            try {
                skip.click();
            } catch (e) {}
        }
    };
    setInterval(sample, 250);
}
