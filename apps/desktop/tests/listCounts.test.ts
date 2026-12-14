// Tests for filter tab counts of list toolbars (SS-261).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import { tabCounts } from "../src/lib/helper/listCounts";

type Row = { id: number; status: number };

const rows: Row[] = [
  { id: 1, status: 1 },
  { id: 2, status: 2 },
  { id: 3, status: 1 },
  { id: 4, status: 3 },
];

test("counts rows per tab and all rows on all tab", () => {
  const counts = tabCounts(rows, ["All", 1, 2, 3], "All", (row) => row.status);
  assert.deepEqual(
    [...counts],
    [
      ["All", 4],
      [1, 2],
      [2, 1],
      [3, 1],
    ],
  );
});

test("tab without rows is 0", () => {
  const counts = tabCounts(rows, ["All", 1, 9], "All", (row) => row.status);
  assert.equal(counts.get(9), 0);
});

test("no rows gives 0 on every tab", () => {
  const counts = tabCounts<Row, string | number>(
    [],
    ["All", 1, 2],
    "All",
    (row) => row.status,
  );
  assert.deepEqual(
    [...counts],
    [
      ["All", 0],
      [1, 0],
      [2, 0],
    ],
  );
});

test("all tab counts rows that have no tab of their own", () => {
  const counts = tabCounts(rows, ["All", 1], "All", (row) => row.status);
  assert.equal(counts.get("All"), 4);
  assert.equal(counts.get(1), 2);
});
