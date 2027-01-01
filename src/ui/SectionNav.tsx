import { useCallback, useEffect, useRef, useState } from "react";

/** Part of a page to jump to: the id of its element, which holds an `h2`. */
export type PageSection = { id: string; title: string };

/**
 * Jumps to the sections of a long page and marks the one being read. A bar
 * that stays at the top; with `beside`, from 1024px a list beside them.
 */
export function SectionNav({
  sections,
  label,
  beside = false,
}: {
  sections: PageSection[];
  label: string;
  beside?: boolean;
}) {
  const nav = useRef<HTMLElement>(null);
  const [current, setCurrent] = useState(sections[0].id);
  // Sections may come later than the page.
  const ids = sections.map((s) => s.id).join(" ");
  // The one jumped to stays marked, even when a short one can't reach the
  // top, until the player scrolls on their own.
  const jumped = useRef<string | null>(null);

  useEffect(() => {
    const main = nav.current?.closest("main");
    if (!main) return;
    const all = ids.split(" ");
    let frame = 0;
    const update = () => {
      frame = 0;
      if (jumped.current) {
        setCurrent(jumped.current);
        return;
      }
      const top = main.getBoundingClientRect().top;
      let at = all[0];
      for (const id of all) {
        const el = document.getElementById(id);
        if (el && el.getBoundingClientRect().top - top <= main.clientHeight * 0.3) at = id;
      }
      // At the bottom the last one can't reach the top: it counts anyway.
      const atEnd =
        main.scrollTop > 0 && main.scrollTop + main.clientHeight >= main.scrollHeight - 2;
      setCurrent(atEnd ? all[all.length - 1] : at);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    const ownScroll = () => {
      jumped.current = null;
    };
    update();
    main.addEventListener("scroll", onScroll, { passive: true });
    main.addEventListener("wheel", ownScroll, { passive: true });
    main.addEventListener("pointerdown", ownScroll);
    main.addEventListener("keydown", ownScroll);
    return () => {
      main.removeEventListener("scroll", onScroll);
      main.removeEventListener("wheel", ownScroll);
      main.removeEventListener("pointerdown", ownScroll);
      main.removeEventListener("keydown", ownScroll);
      cancelAnimationFrame(frame);
    };
  }, [ids]);

  // As a bar on narrow windows the list may not fit: the marked item is
  // scrolled into it, and a fade shows on the side where more items are.
  const list = useRef<HTMLUListElement>(null);
  const [more, setMore] = useState({ before: false, after: false });
  const measure = useCallback(() => {
    const ul = list.current;
    if (!ul) return;
    const before = ul.scrollLeft > 1;
    const after = ul.scrollLeft + ul.clientWidth < ul.scrollWidth - 1;
    setMore((m) => (m.before === before && m.after === after ? m : { before, after }));
  }, []);

  useEffect(() => {
    const ul = list.current;
    const item = ul?.querySelector<HTMLElement>("[aria-current]");
    if (!ul || !item || ul.scrollWidth <= ul.clientWidth) {
      measure();
      return;
    }
    const box = ul.getBoundingClientRect();
    const at = item.getBoundingClientRect();
    if (at.left < box.left) ul.scrollLeft -= box.left - at.left + 24;
    else if (at.right > box.right) ul.scrollLeft += at.right - box.right + 24;
    measure();
  }, [current, ids, measure]);

  useEffect(() => {
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [measure]);

  const fade = [
    more.before ? "transparent, black 1.5rem" : "black",
    more.after ? "black calc(100% - 1.5rem), transparent" : "black",
  ].join(", ");

  function jump(id: string, byKeyboard: boolean) {
    const section = document.getElementById(id);
    if (!section) return;
    jumped.current = id;
    setCurrent(id);
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    section.scrollIntoView({ behavior: still ? "auto" : "smooth", block: "start" });
    // Keyboard users go on reading from there.
    if (byKeyboard) section.querySelector<HTMLElement>("h2")?.focus({ preventScroll: true });
  }

  return (
    <nav
      ref={nav}
      aria-label={label}
      // What is scrolled to stays clear of the bar (index.css).
      data-section-bar={beside ? undefined : ""}
      className={`sticky top-0 z-10 -mx-6 border-b border-border bg-bg px-6 py-2 ${
        beside ? "lg:top-6 lg:mx-0 lg:border-0 lg:bg-transparent lg:p-0" : "xl:-mx-8 xl:px-8"
      }`}
    >
      <ul
        ref={list}
        onScroll={measure}
        style={{ maskImage: `linear-gradient(to right, ${fade})` }}
        className={`flex gap-0.5 overflow-x-auto [scrollbar-width:none] min-[900px]:gap-1 ${
          beside ? "lg:grid lg:gap-0.5 lg:overflow-visible lg:[mask-image:none]!" : ""
        }`}
      >
        {sections.map(({ id, title }) => (
          <li key={id}>
            <button
              type="button"
              onClick={(e) => jump(id, e.detail === 0)}
              aria-current={current === id ? "location" : undefined}
              className={`flex min-h-9 w-full items-center rounded-lg px-2 py-1 text-left text-sm whitespace-nowrap min-[900px]:px-2.5 transition hover:bg-surface-raised hover:text-ink ${
                beside ? "lg:px-3 lg:whitespace-normal" : ""
              } ${current === id ? "bg-surface-raised text-ink" : "text-muted"}`}
            >
              {title}
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
