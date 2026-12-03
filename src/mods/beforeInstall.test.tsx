import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type Install, type Job, type Mod } from "../bindings";
import { useBeforeInstall } from "./beforeInstall";

vi.mock("../bindings", () => ({
  commands: {
    listInstalls: vi.fn(),
    listMods: vi.fn(),
    listJobs: vi.fn(),
    installFreeGame: vi.fn(),
    installIndexMod: vi.fn(),
  },
}));

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const done = (kind: Job["kind"], subject: string): Job => ({
  id: 1,
  kind,
  subject,
  phase: "done",
  received: 1,
  total: 1,
  error: null,
});

const shareware: Install = {
  id: "keen4-2",
  gameId: "keen4",
  versionId: "keen4-1.4-ega",
  label: "Keen 4",
  source: "folder",
  path: "/x",
  addedAt: 0,
};

function hook() {
  const client = new QueryClient();
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={client}>{children}</QueryClientProvider>
  );
  return renderHook(() => useBeforeInstall(undefined, "keen4"), { wrapper }).result;
}

beforeEach(() => {
  vi.mocked(commands.listJobs).mockResolvedValue([]);
  vi.mocked(commands.listInstalls).mockReturnValue(ok([]));
  vi.mocked(commands.listMods).mockReturnValue(ok([]));
  vi.mocked(commands.installFreeGame).mockReset();
  vi.mocked(commands.installIndexMod).mockReset();
});

test("puts the mod below on the free copy that came first", async () => {
  vi.mocked(commands.installFreeGame).mockImplementation(async () => {
    vi.mocked(commands.listInstalls).mockReturnValue(ok([shareware]));
    return done("freeGame", "keen4-1.4-ega");
  });
  vi.mocked(commands.installIndexMod).mockImplementation(async () => {
    vi.mocked(commands.listMods).mockReturnValue(ok([{ id: "lego", indexId: "lego-keen" } as Mod]));
    return done("mod", "lego-keen");
  });
  const result = hook();
  const got = await result.current.run({
    free: { gameId: "keen4", versionId: "keen4-1.4-ega", setup: true, size: 1, installed: false },
    base: { indexId: "lego-keen", name: "Lego Keen" },
    installId: null,
  });
  expect(commands.installIndexMod).toHaveBeenCalledWith("lego-keen", "keen4-2", false, null);
  expect(got).toEqual({ installId: "keen4-2", baseId: "lego" });
});

test("does nothing when nothing has to come first", async () => {
  const result = hook();
  expect(await result.current.run({ installId: "keen4-1" })).toEqual({
    installId: "keen4-1",
    baseId: null,
  });
  expect(commands.installFreeGame).not.toHaveBeenCalled();
  expect(commands.installIndexMod).not.toHaveBeenCalled();
});

test("stops when the mod below fails to install", async () => {
  vi.mocked(commands.installIndexMod).mockResolvedValue({
    ...done("mod", "lego-keen"),
    phase: "failed",
    error: { kind: "network", message: "offline" } as never,
  });
  const result = hook();
  await expect(
    result.current.run({ base: { indexId: "lego-keen", name: "Lego Keen" }, installId: "keen4-1" }),
  ).rejects.toBeTruthy();
});
