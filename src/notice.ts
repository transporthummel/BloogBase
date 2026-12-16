// The notices over the game's window (notice.html, src-tauri/src/notice.rs).
// The app gives their texts by name in `window.__NOTICES__`, with the
// language as `lang`, and calls
// `playNotice` with a name and how long it stays (ms, its fade-out
// included) just before it shows the window.
import "@fontsource-variable/inter";

declare global {
  interface Window {
    __NOTICES__?: Record<string, string>;
    playNotice?: (name: string, ms: number) => void;
  }
}

document.documentElement.lang = window.__NOTICES__?.lang ?? "en";

const notice = document.getElementById("notice");
if (notice) {
  window.playNotice = (name, ms) => {
    notice.textContent = window.__NOTICES__?.[name] ?? "";
    notice.dataset.notice = name;
    // The fade-out takes the last 300 ms.
    notice.style.setProperty("--out-at", `${ms - 300}ms`);
    notice.classList.remove("on");
    // Reading the layout restarts the animation.
    void notice.offsetWidth;
    notice.classList.add("on");
  };
}
