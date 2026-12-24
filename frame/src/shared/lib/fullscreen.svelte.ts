import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * Whether the window is in macOS fullscreen, where AppKit hides the traffic
 * lights and the row the chrome keeps for them is empty. Native says so the
 * moment a transition begins, from AppKit's own notifications, so the chrome
 * moves with the window whether or not its size changes (a window filling
 * the desktop is as large as a fullscreen one). The window is asked once at
 * the start, for one restored already in fullscreen.
 */
let full = $state(false);
let watching = false;
// A notification is newer than any answer to the first question.
let heard = 0;

export function fullscreen(): boolean {
  if (!watching) {
    watching = true;
    window.addEventListener("basunanda:fullscreen", (event) => {
      heard += 1;
      full = (event as CustomEvent<unknown>).detail === true;
    });
    // A transition native did not announce (the window manager, a page
    // taking the screen) still resizes the window; ask again then, so the
    // fullscreen style and inset follow the window that exists.
    window.addEventListener("resize", () => {
      const before = heard;
      try {
        void getCurrentWindow()
          .isFullscreen()
          .then(
            (value) => {
              if (heard === before) full = value;
            },
            () => {},
          );
      } catch {
        // Outside the app's own window there is no window to ask.
      }
    });
    try {
      void getCurrentWindow()
        .isFullscreen()
        .then(
          (value) => {
            if (heard === 0) full = value;
          },
          () => {},
        );
    } catch {
      // Outside the app's own window there is no window to ask.
    }
  }
  return full;
}
