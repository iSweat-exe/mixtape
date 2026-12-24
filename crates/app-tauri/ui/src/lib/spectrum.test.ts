import { expect, test } from "bun:test";

import { settle } from "./spectrum";

test("bars rise at once and fall slowly", () => {
  const up = settle([0, 1], [1, 0]);
  expect(up[0]).toBeGreaterThan(0.5);
  expect(up[1]).toBeGreaterThan(0.8);
});
