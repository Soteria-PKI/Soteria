// Tests for stock that a service order save takes (SS-258 K2, K5).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  neededStock,
  STATUS_ARCHIVED,
  STATUS_FINISHED,
  STATUS_IN_PROGRESS,
  STATUS_WAITING,
  type StockLine,
  takesStock,
} from "../src/lib/serviceOrderStatus";

const line = (kind: string, id: number, quantity: number | null): StockLine => ({
  kind,
  id,
  quantity,
});

test("only En cours and Fini take stock", () => {
  assert.equal(takesStock(STATUS_WAITING), false);
  assert.equal(takesStock(STATUS_IN_PROGRESS), true);
  assert.equal(takesStock(STATUS_FINISHED), true);
  assert.equal(takesStock(STATUS_ARCHIVED), false);
});

test("new line needs its full quantity", () => {
  const draft = [line("item", 1, 3), line("assembly", 1, 9)];
  assert.equal(neededStock(draft, [], "item", 1), 3);
  // Same id of another kind is another target.
  assert.equal(neededStock(draft, [], "assembly", 1), 9);
  assert.equal(neededStock(draft, [], "item", 2), 0);
});

test("held quantity counts against draft quantity", () => {
  const saved = [line("item", 1, 5)];
  assert.equal(neededStock([line("item", 1, 8)], saved, "item", 1), 3);
  assert.equal(neededStock([line("item", 1, 5)], saved, "item", 1), 0);
  assert.equal(neededStock([line("item", 1, 2)], saved, "item", 1), -3);
});

test("all draft lines of a target count together", () => {
  const draft = [line("item", 1, 2), line("item", 1, 4), line("item", 2, 7)];
  assert.equal(neededStock(draft, [line("item", 1, 1)], "item", 1), 5);
});

test("removed held line no longer counts", () => {
  const saved = [line("item", 1, 5), line("item", 2, 4)];
  // Item 1 removed: save gives its 5 back, so nothing more is needed.
  assert.equal(neededStock([line("item", 2, 4)], saved, "item", 1), -5);
  // Removed, then added again with 6: 1 more.
  assert.equal(neededStock([line("item", 1, 6)], saved, "item", 1), 1);
});

test("empty quantity counts 0", () => {
  assert.equal(neededStock([line("item", 1, null)], [], "item", 1), 0);
});
