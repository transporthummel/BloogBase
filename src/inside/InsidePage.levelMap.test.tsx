import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type Profile } from "../bindings";
import { profile } from "../profile/ProfileDetail.fixtures";
import { empty, level, open, picture, reset } from "./InsidePage.fixtures";

vi.mock(
  "@tanstack/react-router",
  async () => (await import("../profile/ProfileDetail.mocks")).router,
);
vi.mock("@tauri-apps/api/core", async () => (await import("./InsidePage.mocks")).core);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("../bindings", async () => (await import("./InsidePage.mocks")).insideBindings());

beforeEach(reset);

test("a level's map opens only when it's picked", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({
    status: "ok",
    data: "data:image/png;base64,x",
  });
  open({ ...empty, levels: [level(1, { name: "The Attic", entry: "Keen climbs up" })] });
  const card = await screen.findByRole("button", { name: /The Attic/ });
  expect(commands.insightMap).not.toHaveBeenCalled();
  await userEvent.click(card);
  const dialog = screen.getByRole("dialog", { name: "The Attic" });
  const map = await picture();
  // Its size only here; the list has no room for it.
  expect(within(dialog).getByText("Keen climbs up · 40 × 30 tiles")).toBeVisible();
  expect(screen.getAllByText(/40 × 30/)).toHaveLength(1);
  expect(within(dialog).getByText("Level 1")).toBeVisible();
  expect(map).toHaveAttribute("src", "data:image/png;base64,x");
  expect(commands.insightMap).toHaveBeenCalledWith(profile.id, null, 1, "normal");
  expect(within(dialog).getByRole("group", { name: "Picture of the level" })).toHaveFocus();
  const twice = within(dialog).getByRole("button", { name: "Double size" });
  await userEvent.click(twice);
  expect(twice).toHaveAttribute("aria-pressed", "true");
  await userEvent.click(within(dialog).getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("arrows lead from level to level", async () => {
  vi.mocked(commands.insightMap).mockImplementation((_, __, n) =>
    Promise.resolve({ status: "ok", data: n === 2 ? null : `data:image/png;base64,${n}` }),
  );
  open({ ...empty, levels: [level(1), level(2), level(4)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  expect(screen.getByRole("button", { name: "Previous level" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  const next = screen.getByRole("button", { name: "Next level" });
  await userEvent.click(next);
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
  expect(screen.getByText("Level 2", { selector: "[aria-live]" })).toHaveAttribute(
    "aria-live",
    "polite",
  );
  // One that can't be drawn doesn't end the way.
  expect(await screen.findByText(/can't draw this level/)).toBeVisible();
  expect(next).toHaveFocus();
  await userEvent.click(next);
  const map = await picture();
  expect(map).toHaveAttribute("src", "data:image/png;base64,4");
  // At the end it keeps the focus and leads nowhere.
  expect(next).toHaveAttribute("aria-disabled", "true");
  await userEvent.click(next);
  expect(next).toHaveFocus();
  expect(screen.getByRole("dialog", { name: "Level 4" })).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Previous level" }));
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
});

test("the arrow keys lead from level to level, unless they move the picture", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: "data:x" });
  open({ ...empty, levels: [level(1), level(2)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  // The picture has the focus.
  await userEvent.keyboard("{ArrowLeft}{ArrowRight}");
  expect(await screen.findByRole("dialog", { name: "Level 2" })).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Original size" }));
  act(() => screen.getByRole("group", { name: "Picture of the level" }).focus());
  await userEvent.keyboard("{ArrowLeft}");
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
  // Page Up and Page Down always do.
  await userEvent.keyboard("{PageUp}");
  expect(screen.getByRole("dialog", { name: "Level 1" })).toBeVisible();
  // Everywhere else they do too.
  act(() => screen.getByRole("button", { name: "Original size" }).focus());
  await userEvent.keyboard("{ArrowRight}");
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
});

test("a click on the whole level enlarges it there", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: "data:x" });
  open({ ...empty, levels: [level(1)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  const box = screen.getByRole("group", { name: "Picture of the level" });
  const img = await picture();
  // 1000 × 500, shown at half its size in the middle of 500 × 450.
  Object.defineProperties(img, { naturalWidth: { value: 1000 }, naturalHeight: { value: 500 } });
  img.getBoundingClientRect = () => new DOMRect(0, 0, 500, 450);
  for (const [name, value] of Object.entries({
    scrollWidth: 1000,
    scrollHeight: 500,
    clientWidth: 500,
    clientHeight: 400,
  }))
    Object.defineProperty(box, name, { value });
  // Beside it nothing happens.
  fireEvent.click(img, { clientX: 250, clientY: 20 });
  expect(screen.getByRole("button", { name: "Whole level" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  fireEvent.click(img, { clientX: 300, clientY: 225 });
  expect(screen.getByRole("button", { name: "Original size" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect([box.scrollLeft, box.scrollTop]).toEqual([350, 50]);
});

test("the levels next to the one shown are drawn ahead", async () => {
  let draw = () => {};
  vi.mocked(commands.insightMap).mockImplementation((_, __, n) => {
    const drawn = { status: "ok" as const, data: `data:image/png;base64,${n}` };
    // The last one takes its time.
    if (n !== 3) return Promise.resolve(drawn);
    return new Promise((resolve) => (draw = () => resolve(drawn)));
  });
  open({ ...empty, levels: [level(1), level(2), level(3), level(4)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  await waitFor(() =>
    expect(commands.insightMap).toHaveBeenCalledWith(profile.id, null, 2, "normal"),
  );
  expect(commands.insightMap).toHaveBeenCalledTimes(2);
  const next = screen.getByRole("button", { name: "Next level" });
  await userEvent.click(next);
  expect(await picture()).toHaveAttribute("src", "data:image/png;base64,2");
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).queryByRole("status")).toBeNull();
  await userEvent.click(next);
  // Not there yet: the last one stays, with a sign that it loads.
  expect(within(dialog).getByRole("status")).toBeVisible();
  expect(await picture()).toHaveAttribute("src", "data:image/png;base64,2");
  draw();
  await waitFor(() => expect(within(dialog).queryByRole("status")).toBeNull());
});

test("says when a level can't be drawn", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: null });
  open({ ...empty, levels: [level(1)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  expect(await screen.findByText(/can't draw this level/)).toBeVisible();
});

/** A level dialog whose levels have a Lick, as `more` says of the profile. */
async function openLevel(more: Partial<Profile>, sprites = true) {
  const places = [
    { level: 1, easy: 1, normal: 2, hard: 3 },
    { level: 2, easy: 0, normal: 0, hard: 1 },
  ];
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: {
      enemies: [{ id: "Lick", look: 0, image: null, points: null, levels: places }],
      items: [],
      sprites,
      ownNames: false,
    },
  });
  vi.mocked(commands.insightMap).mockImplementation((_, __, n, view) =>
    Promise.resolve({ status: "ok", data: `data:${n}-${view}` }),
  );
  open({ ...empty, levels: [level(1), level(2)] }, false, [], more);
  await screen.findByText("Lick");
  await userEvent.click(screen.getByRole("button", { name: /Level 1/ }));
}

test("a level on a difficulty in Keen 4-6, at first on normal", async () => {
  await openLevel({ gameId: "keen4" });
  const choice = screen.getByRole("combobox", { name: "Characters" });
  expect(
    within(choice)
      .getAllByRole("option")
      .map((o) => o.textContent),
  ).toEqual(["None", "On Easy", "On Normal", "On Hard"]);
  expect(await picture()).toHaveAttribute("src", "data:1-normal");
  await userEvent.selectOptions(choice, "On Hard");
  const shows = async (name: string, src: string) => {
    expect(screen.getByRole("dialog", { name })).toBeVisible();
    await waitFor(async () => expect(await picture()).toHaveAttribute("src", src));
  };
  await shows("Level 1", "data:1-hard");
  const here = screen.getByRole("list", { name: "In this level" });
  expect(here).toHaveTextContent("Lick3");
  // It stays for the other levels, and when the dialog opens again.
  await userEvent.click(screen.getByRole("button", { name: "Next level" }));
  await shows("Level 2", "data:2-hard");
  await userEvent.click(screen.getByRole("button", { name: "Close" }));
  await userEvent.click(screen.getByRole("button", { name: /Level 1/ }));
  await shows("Level 1", "data:1-hard");
  await userEvent.selectOptions(screen.getByRole("combobox"), "None");
  await shows("Level 1", "data:1-null");
  expect(screen.getByRole("list", { name: "In this level" })).toHaveTextContent("Lick1–3");
});

test("an enemy that isn't there on a difficulty isn't listed for it", async () => {
  await openLevel({ gameId: "keen4" });
  await userEvent.click(screen.getByRole("button", { name: "Next level" }));
  const here = screen.getByRole("list", { name: "In this level" });
  expect(here).not.toHaveTextContent("Lick");
  await userEvent.selectOptions(screen.getByRole("combobox"), "On Hard");
  expect(here).toHaveTextContent("Lick1");
});

test("Keen 1-3 are the same on every difficulty", async () => {
  await openLevel({ gameId: "keen1" });
  const options = within(screen.getByRole("combobox", { name: "Characters" })).getAllByRole(
    "option",
  );
  expect(options.map((o) => o.textContent)).toEqual(["None", "All"]);
});

test("no choice where there are no known sprites", async () => {
  await openLevel({ gameId: "keen4" }, false);
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.getByRole("list", { name: "In this level" })).toHaveTextContent("Lick1–3");
});
