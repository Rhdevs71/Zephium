// Basunanda's own scriptlet, run only from Basunanda's built-in rules: keeps
// YouTube's cinema (theater) mode across browser restarts. YouTube stores
// that choice in the `wide` session cookie, which dies with the browser
// process, so the choice is backed up in the site's local storage and the
// cookie is restored from it at document start; a watch page that loaded
// without the cookie reloads once so the player lays out wide. Toggling
// cinema off writes `wide=0`, which replaces the backup, so the restore
// never fights the user's latest choice. See docs/adblock.md.
function basunandaYoutubeWide() {
    const KEY = 'basunanda-wide';
    const GUARD = 'basunanda-wide-restored';
    const read = () => {
        const match = /(?:^|;\s*)wide=([01])(?:;|$)/.exec(document.cookie);
        return match === null ? undefined : match[1];
    };
    const store = (storage, key, value) => {
        try {
            if (value === undefined) {
                return storage.getItem(key) ?? undefined;
            }
            storage.setItem(key, value);
            return value;
        } catch (e) {
            return undefined;
        }
    };
    let backed = store(localStorage, KEY);
    if (backed !== '0' && backed !== '1') {
        backed = undefined;
    }
    if (read() === undefined && backed !== undefined) {
        document.cookie = `wide=${backed}; path=/`;
        // The page was served and laid out without the cookie; only a wide
        // watch page differs from the default, and only once per session, so
        // a cookie the browser refuses cannot loop the reload.
        if (backed === '1' && location.pathname === '/watch'
            && store(sessionStorage, GUARD) === undefined) {
            store(sessionStorage, GUARD, '1');
            location.reload();
            return;
        }
    }
    const backup = () => {
        const value = read();
        if (value !== undefined && value !== backed) {
            backed = value;
            store(localStorage, KEY, value);
        }
    };
    backup();
    // YouTube writes the cookie when the size button is used; there is no
    // cookie-change event every engine here has, so the value is sampled.
    setInterval(backup, 1000);
    document.addEventListener('pagehide', backup);
}
