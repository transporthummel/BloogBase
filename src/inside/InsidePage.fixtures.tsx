import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, vi } from "vitest";
import {
  commands,
  type Insight,
  type LevelInfo,
  type LevelThumbnail,
  type Profile,
} from "../bindings";
import { profile } from "../profile/ProfileDetail.fixtures";
import { InsidePage } from "./InsidePage";

export const level = (number: number, more: Partial<LevelInfo> = {}): LevelInfo => ({
  number,
  kind: "level",
  name: null,
  entry: null,
  width: 40,
  height: 30,
  change: null,
  offMap: false,
  characters: [],
  playable: false,
  ...more,
});

export const empty: Insight = {
  levels: [],
  newTitle: null,
  contents: null,
  files: { graphics: [], sound: [], texts: [], program: [] },
  texts: [],
  patches: 0,
  knownPatches: [],
  otherPatches: 0,
  tool: null,
  parts: [],
};

export function open(
  insight: Insight,
  levelPack = false,
  thumbnails: LevelThumbnail[] = [],
  more: Partial<Profile> = {},
) {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [{ ...profile, modId: "m", levelPack, ...more }],
  });
  vi.mocked(commands.profileInsight).mockResolvedValue({ status: "ok", data: insight });
  vi.mocked(commands.insightThumbnails).mockImplementation(async (_, __, { onmessage }) => {
    thumbnails.forEach(onmessage);
    return { status: "ok", data: thumbnails.length };
  });
  return render(
    <QueryClientProvider client={new QueryClient()}>
      <InsidePage profileId={profile.id} />
    </QueryClientProvider>,
  );
}

/** The picture in the level dialog, once it's there. */
export const picture = () =>
  waitFor(() => {
    const img = screen.getByRole("group", { name: "Picture of the level" }).querySelector("img");
    if (!img) throw new Error("no picture");
    return img;
  });

/** Picks an entry of the export menu, once its folder's name is known. */
export async function exportFrom(entry: string, menu = "Export") {
  await userEvent.click(await screen.findByRole("button", { name: menu }));
  const item = await screen.findByRole("menuitem", { name: entry });
  await waitFor(() => expect(item).toBeEnabled());
  await userEvent.click(item);
}

/** Before each test: nothing in the levels. */
export function reset() {
  vi.clearAllMocks();
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: { enemies: [], items: [], sprites: false, ownNames: false },
  });
}
