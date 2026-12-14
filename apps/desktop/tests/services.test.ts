// Tests for text and totals of services pages (SS-245).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type EditLine,
  finalPrice,
  formatDuration,
  formatMoney,
  serviceState,
  totals,
} from "../src/lib/services";
import type { CompleteService } from "../src/lib/types/CompleteService";

const line = (
  kind: EditLine["kind"],
  unitPrice: number,
  quantity: number | null,
  duration = 0,
): EditLine => ({
  kind,
  id: 1,
  name: "x",
  sku: null,
  unitPrice,
  duration,
  quantity,
});

const withStatus = (statusId: number, hasUnpublishedChanges = false) =>
  ({ service: { statusId }, hasUnpublishedChanges }) as CompleteService;

test("money has a dollar sign, 2 decimals, and thousands separators", () => {
  assert.equal(formatMoney(289.97), "$289.97");
  assert.equal(formatMoney(1234.5), "$1,234.50");
});

test("duration shows hours and minutes, without zero parts", () => {
  assert.equal(formatDuration(45), "45m");
  assert.equal(formatDuration(60), "1h");
  assert.equal(formatDuration(90), "1h 30m");
});

test("status cell follows status and unpublished changes", () => {
  assert.equal(serviceState(withStatus(1)), "draft");
  assert.equal(serviceState(withStatus(2)), "published");
  assert.equal(serviceState(withStatus(2, true)), "unpublished");
  assert.equal(serviceState(withStatus(3)), "archived");
});

test("totals add each kind, and an empty quantity counts as 0", () => {
  const result = totals([
    line("labour", 120, 1, 60),
    line("labour", 44, 1, 30),
    line("item", 17.99, 2),
    line("item", 89.99, null),
    line("assembly", 10, 3),
  ]);
  assert.equal(result.labour, 164);
  assert.ok(Math.abs(result.item - 35.98) < 1e-9);
  assert.equal(result.assembly, 30);
  assert.ok(Math.abs(result.calculated - 229.98) < 1e-9);
  assert.equal(result.duration, 90);
});

test("manual price replaces calculated price", () => {
  assert.equal(finalPrice(null, 289.97), 289.97);
  assert.equal(finalPrice(279.99, 289.97), 279.99);
  assert.equal(finalPrice(0, 289.97), 0);
});
