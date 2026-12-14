// Tests for order ids of new purchase orders (SS-260).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import { nextOrderIdFrom } from "../src/lib/purchaseOrders";

const orders = (...ids: string[]) => ids.map((orderId) => ({ orderId }));

test("first order of a year is 001", () => {
  assert.equal(nextOrderIdFrom([], 2026), "PO-2026-001");
  assert.equal(nextOrderIdFrom(orders("PO-2025-007"), 2026), "PO-2026-001");
});

test("next order follows highest number, gaps stay", () => {
  assert.equal(
    nextOrderIdFrom(orders("PO-2026-001", "PO-2026-009", "PO-2026-004"), 2026),
    "PO-2026-010",
  );
});

test("other years do not count", () => {
  assert.equal(
    nextOrderIdFrom(orders("PO-2025-050", "PO-2026-002", "PO-2027-099"), 2026),
    "PO-2026-003",
  );
});

test("order ids without a number do not count", () => {
  assert.equal(
    nextOrderIdFrom(
      orders("PO-2026-abc", "PO-2026-", "Old order", "PO-2026-002"),
      2026,
    ),
    "PO-2026-003",
  );
});

test("numbers above 999 keep all digits", () => {
  assert.equal(nextOrderIdFrom(orders("PO-2026-999"), 2026), "PO-2026-1000");
});
