// The notice over the game's window (notice.html, src-tauri/src/notice.rs).
// The app gives its text in `window.__NOTICE__` and calls `replayNotice` at
// each save, just before it shows the window.
import "@fontsource-variable/inter";

declare global {
  interface Window {
    __NOTICE__?: string;
    replayNotice?: () => void;
  }
}

const notice = document.getElementById("notice");
if (notice) {
  notice.textContent = window.__NOTICE__ ?? "";
  window.replayNotice = () => {
    notice.classList.remove("on");
    // Reading the layout restarts the animation.
    void notice.offsetWidth;
    notice.classList.add("on");
  };
}
