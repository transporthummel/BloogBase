/** Each game's KeenWiki page, by game id. */
export const GAME_PAGES: Record<string, string> = {
  keen1: "https://keenwiki.shikadi.net/wiki/Keen_1",
  keen2: "https://keenwiki.shikadi.net/wiki/Keen_2",
  keen3: "https://keenwiki.shikadi.net/wiki/Keen_3",
  keen4: "https://keenwiki.shikadi.net/wiki/Keen_4",
  keen5: "https://keenwiki.shikadi.net/wiki/Keen_5",
  keen6: "https://keenwiki.shikadi.net/wiki/Keen_6",
  kdreams: "https://keenwiki.shikadi.net/wiki/Keen_Dreams",
};

/**
 * Scans of the printed manuals, by game id. Only linked, never shipped or
 * downloaded: they are copyrighted, without a permission to pass them on.
 */
export const GAME_MANUALS: Record<string, string> = {
  keen6: "https://files.shikadi.net/keenwiki/documents/keen6_manual.pdf",
  kdreams: "https://files.shikadi.net/keenwiki/documents/keen_dreams_manual.pdf",
};
