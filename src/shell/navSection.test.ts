import { expect, test } from "vitest";
import { lastSection } from "./navSection";

test("a series' page belongs to the section it was opened from", () => {
  expect(lastSection("/discover", "/")).toBe("/");
  expect(lastSection("/", "/discover")).toBe("/discover");
  // Through a mod's page, which belongs to neither.
  expect(lastSection("/", "/profiles/aurora")).toBe("/");
  expect(lastSection("/", "/series/keen-4-5")).toBe("/");
  expect(lastSection("/discover", "/series/keen-4-5")).toBe("/discover");
});
