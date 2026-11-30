import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Job } from "../bindings";
import { JobRow } from "./JobList";

const job: Job = {
  id: 1,
  kind: "mod",
  subject: "aurora-bliss",
  phase: "waiting",
  received: 0,
  total: 0,
  error: null,
};

test("an update waiting for its game says so", () => {
  render(<JobRow job={job} label="Aurora" />);
  expect(screen.getByRole("status")).toHaveTextContent("Waiting for the game to end…");
});

test("an export counts what it copied", () => {
  const exporting: Job = { ...job, kind: "export", phase: "copying", received: 0, total: 0 };
  const { rerender } = render(<JobRow job={exporting} label="Export of Aurora" />);
  expect(screen.getByRole("status")).toHaveTextContent("Copying…");
  rerender(<JobRow job={{ ...exporting, received: 1_572_864, total: 3_145_728 }} label="x" />);
  expect(screen.getByRole("status")).toHaveTextContent(/Copied 1\.5 of 3(\.0)? MB/);
});
