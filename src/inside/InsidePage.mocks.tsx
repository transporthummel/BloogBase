import { vi } from "vitest";
import { bindings } from "../profile/ProfileDetail.mocks";

/** For `vi.mock` in the tests of `InsidePage`, as `ProfileDetail.mocks`. */
export function insideBindings() {
  const mocked = bindings();
  return {
    ...mocked,
    commands: {
      ...mocked.commands,
      profileInsight: vi.fn(),
      insightMap: vi.fn(),
      insightThumbnails: vi.fn(),
      exportLevelPictures: vi.fn(),
      insightTiles: vi.fn(),
      insightGraphics: vi.fn(),
      insightThings: vi.fn(),
      exportThings: vi.fn(),
      insightSound: vi.fn(),
      exportSounds: vi.fn(),
    },
  };
}

export const core = {
  convertFileSrc: (p: string) => `asset://${p}`,
  Channel: class {
    constructor(public onmessage: (message: unknown) => void) {}
  },
};
