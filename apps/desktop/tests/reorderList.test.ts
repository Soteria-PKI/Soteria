// Tests for logic of "To reorder" view (SS-260).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  belowZeroText,
  calculationText,
  canCreatePurchaseOrder,
  groupByVendor,
  initialRowState,
  kitPartsOf,
  lineNeedsReorder,
  needDateText,
  needLabel,
  neededForOrdersKeys,
  orderDateText,
  orderLabel,
  orderStatus,
  reasonText,
  reorderCount,
  reorderPurchaseOrder,
  rowKey,
  type RowState,
  selectedVendorId,
  visibleRows,
} from "../src/lib/reorderList";
import type { NeedDateSource } from "../src/lib/types/NeedDateSource";
import type { OnOrderStatus } from "../src/lib/types/OnOrderStatus";
import type { ReorderKind } from "../src/lib/types/ReorderKind";
import type { ReorderNeed } from "../src/lib/types/ReorderNeed";
import type { ReorderOnOrder } from "../src/lib/types/ReorderOnOrder";
import type { ReorderRow } from "../src/lib/types/ReorderRow";
import type { ReorderVendor } from "../src/lib/types/ReorderVendor";

const zed = (cost: number | null): ReorderVendor => ({
  vendorId: 1,
  name: "Zed Parts",
  cost,
  vendorSku: null,
});
const acme = (cost: number | null): ReorderVendor => ({
  vendorId: 2,
  name: "Acme",
  cost,
  vendorSku: "A-1",
});

const row = (
  kind: ReorderKind,
  id: number,
  vendors: ReorderVendor[],
  suggestedQuantity = 2,
): ReorderRow => ({
  kind,
  id,
  name: `${kind} ${id}`,
  sku: null,
  stock: -2,
  kitNeed: 0,
  threshold: null,
  reason: "neededForOrders",
  suggestedQuantity,
  preferredVendorId: vendors[0]?.vendorId ?? null,
  vendors,
  needs: [],
  openOrders: [],
  onOrder: 0,
  shortage: 0,
  covered: false,
});

// Item 1 and box 1 share an id: keys must differ.
const pad = row("item", 1, [zed(4), acme(3.5)]);
const padBox = row("itemBox", 1, [acme(40)], 1);
const bolt = row("item", 2, [zed(null)], 5);
const nut = row("item", 3, []);
const rows = [pad, padBox, bolt, nut];

test("groups by preferred vendor, by name, No vendor last", () => {
  const groups = groupByVendor(rows, new Map());
  assert.deepEqual(
    groups.map((g) => [g.vendorId, g.vendorName, g.rows.map(rowKey)]),
    [
      [2, "Acme", ["itemBox:1"]],
      [1, "Zed Parts", ["item:1", "item:2"]],
      [null, "No vendor", ["item:3"]],
    ],
  );
});

test("override moves a row to another vendor of its links", () => {
  const overrides = new Map([[rowKey(pad), 2]]);
  assert.equal(selectedVendorId(pad, overrides), 2);
  const groups = groupByVendor(rows, overrides);
  assert.deepEqual(
    groups.map((g) => [g.vendorName, g.rows.map(rowKey)]),
    [
      ["Acme", ["item:1", "itemBox:1"]],
      ["Zed Parts", ["item:2"]],
      ["No vendor", ["item:3"]],
    ],
  );
});

test("override to a vendor without a link is ignored", () => {
  const overrides = new Map([
    [rowKey(bolt), 2],
    [rowKey(nut), 1],
  ]);
  assert.equal(selectedVendorId(bolt, overrides), 1);
  assert.equal(selectedVendorId(nut, overrides), null);
});

test("rows are checked with suggested quantity when view opens", () => {
  assert.deepEqual(initialRowState(bolt), { checked: true, quantity: 5 });
});

test("PO input has only checked rows, items and boxes apart, link cost", () => {
  const states = new Map<string, RowState>([
    [rowKey(pad), { checked: true, quantity: 7 }],
    [rowKey(padBox), { checked: true, quantity: 1 }],
    [rowKey(nut), { checked: false, quantity: 1 }],
  ]);
  // Acme group after override of pad, plus nut sent to Acme from dialog.
  const input = reorderPurchaseOrder(
    { id: 2, name: "Acme" },
    [pad, padBox, nut],
    states,
    "PO-2026-004",
    "2026-12-14",
  );
  assert.deepEqual(input, {
    purchaseOrder: {
      id: 0,
      orderId: "PO-2026-004",
      name: "Reorder Acme",
      vendorId: 2,
      orderDate: "2026-12-14",
      arrivalDate: null,
      statusId: 1,
    },
    items: [{ id: 1, quantity: 7, cost: 3.5 }],
    itemBoxes: [{ id: 1, quantity: 1, cost: 40 }],
  });
});

test("line without a link to vendor, or without a cost, has empty cost", () => {
  const input = reorderPurchaseOrder(
    { id: 1, name: "Zed Parts" },
    [bolt, nut],
    new Map(),
    "PO-2026-005",
    "2026-12-14",
  );
  // Rows without state: checked, suggested quantity.
  assert.deepEqual(input.items, [
    { id: 2, quantity: 5, cost: null },
    { id: 3, quantity: 2, cost: null },
  ]);
  assert.deepEqual(input.itemBoxes, []);
});

test("Create PO needs a checked row and quantities of 1 or more", () => {
  const states = (quantity: number | null, checked = true) =>
    new Map<string, RowState>([[rowKey(bolt), { checked, quantity }]]);
  assert.equal(canCreatePurchaseOrder([bolt], states(1)), true);
  assert.equal(canCreatePurchaseOrder([bolt], states(0)), false);
  assert.equal(canCreatePurchaseOrder([bolt], states(1.5)), false);
  assert.equal(canCreatePurchaseOrder([bolt], states(null)), false);
  assert.equal(canCreatePurchaseOrder([bolt], states(1, false)), false);
  // An unchecked row with a bad quantity does not block.
  const mixed = new Map<string, RowState>([
    [rowKey(bolt), { checked: false, quantity: 0 }],
    [rowKey(pad), { checked: true, quantity: 3 }],
  ]);
  assert.equal(canCreatePurchaseOrder([bolt, pad], mixed), true);
  assert.throws(() =>
    reorderPurchaseOrder(
      { id: 1, name: "Zed Parts" },
      [bolt],
      states(0),
      "PO-2026-006",
      "2026-12-14",
    ),
  );
});

test("reason text", () => {
  assert.equal(reasonText("neededForOrders"), "Needed for SO's");
  assert.equal(reasonText("lowStock"), "Low stock");
});

test("banner text has singular for 1", () => {
  assert.equal(belowZeroText(1), "1 item has stock below zero.");
  assert.equal(belowZeroText(3), "3 items have stock below zero.");
});

test("needed for orders keys skip low stock rows", () => {
  const low: ReorderRow = { ...row("item", 4, []), stock: 2, reason: "lowStock" };
  assert.deepEqual(
    [...neededForOrdersKeys([pad, padBox, low])],
    ["item:1", "itemBox:1"],
  );
});

test("kit parts skip links with no kit or no item", () => {
  const parts = kitPartsOf([
    { id: 1, assemblyId: 7, itemId: 1, quantity: 2 },
    { id: 2, assemblyId: 7, itemId: 3, quantity: null },
    { id: 3, assemblyId: 8, itemId: null, quantity: 1 },
    { id: 4, assemblyId: null, itemId: 2, quantity: 1 },
  ]);
  assert.deepEqual([...parts], [[7, [1, 3]]]);
});

test("reorder on item line, on kit with a needed part, never on labour", () => {
  // item:1 is needed; box 2 shares id 2 with item 2, which is not
  const needed = new Set(["item:1", "itemBox:2"]);
  const parts = new Map([[7, [2, 1]], [8, [2]]]);
  const needs = (kind: "item" | "labour" | "assembly", id: number) =>
    lineNeedsReorder({ kind, id }, needed, parts);
  assert.equal(needs("item", 1), true);
  assert.equal(needs("item", 2), false);
  assert.equal(needs("assembly", 7), true);
  assert.equal(needs("assembly", 8), false);
  assert.equal(needs("assembly", 9), false);
  assert.equal(needs("labour", 1), false);
});

test("covered rows hide, start unchecked and do not count", () => {
  const plug: ReorderRow = { ...row("item", 5, [zed(1)]), covered: true };
  const all = [pad, plug];
  assert.deepEqual(visibleRows(all, false), [pad]);
  assert.deepEqual(visibleRows(all, true), all);
  assert.equal(initialRowState(plug).checked, false);
  assert.equal(initialRowState(pad).checked, true);
  assert.equal(reorderCount(all), 1);
});

const soNeed = (
  serviceOrderId: number,
  neededBy: string,
  dateSource: NeedDateSource,
  quantity: number,
): ReorderNeed => ({ serviceOrderId, neededBy, dateSource, quantity });

// Status by default: no date, counts, else too late.
const poLine = (
  arrivalDate: string | null,
  quantity: number,
  countedQuantity: number,
  status: OnOrderStatus = arrivalDate === null
    ? "noDate"
    : countedQuantity > 0
      ? "counts"
      : "tooLate",
): ReorderOnOrder => ({
  purchaseOrderId: 6,
  orderId: "PO-2026-006",
  arrivalDate,
  quantity,
  countedQuantity,
  status,
});

test("need text names order, quantity, date and its source", () => {
  const need = soNeed(13, "2026-12-18", "appointment", 4);
  assert.equal(needLabel(need), "SO #13 · 4");
  assert.equal(needDateText(need), "needed by Dec 18 (appointment)");
  assert.equal(
    needDateText(soNeed(15, "2026-12-20", "dueDate", 2)),
    "needed by Dec 20 (due date − 2 days)",
  );
  assert.equal(
    needDateText(soNeed(16, "2026-12-14", "noDate", 1)),
    "needed by Dec 14 (no date)",
  );
});

test("open order text and status: counts, extra, too late, no arrival date", () => {
  const inTime = poLine("2026-12-16", 3, 3);
  assert.equal(orderLabel(inTime), "PO-2026-006 · 3");
  assert.equal(orderDateText(inTime), "arrives Dec 16");
  assert.deepEqual(orderStatus(inTime), { text: "counts", tone: "completed" });
  assert.deepEqual(orderStatus(poLine("2026-12-30", 2, 0)), {
    text: "too late",
    tone: "awaiting",
  });
  assert.deepEqual(orderStatus(poLine("2026-12-20", 10, 2)), {
    text: "counts 2",
    tone: "completed",
  });
  // In time, but stock already covers needs.
  assert.deepEqual(orderStatus(poLine("2026-12-16", 4, 0, "extra")), {
    text: "extra",
    tone: "neutral",
  });
  const undated = poLine(null, 5, 0);
  assert.equal(orderDateText(undated), "no arrival date");
  assert.equal(orderStatus(undated), null);
});

test("calculation line adds up to suggested quantity", () => {
  // PO 7 (Dec 30) arrives after SO 15 (Dec 20): SO 15 misses 1.
  const filter: ReorderRow = {
    ...row("item", 10, [], 3),
    stock: -4,
    threshold: 4,
    needs: [
      soNeed(13, "2026-12-18", "appointment", 4),
      soNeed(15, "2026-12-20", "dueDate", 2),
    ],
    openOrders: [poLine("2026-12-16", 3, 3), poLine("2026-12-30", 2, 0)],
    onOrder: 5,
    shortage: 1,
  };
  assert.equal(
    calculationText(filter),
    "Stock 2 − needs 6 + on order 5 = 1, 1 not covered in time → suggested 3 (threshold 4)",
  );
  // Shortage wins: needs 4 today, PO 20 arrives tomorrow.
  const late: ReorderRow = {
    ...row("item", 10, [], 4),
    stock: -4,
    threshold: 4,
    needs: [soNeed(13, "2026-12-14", "noDate", 4)],
    openOrders: [poLine("2026-12-15", 20, 0)],
    onOrder: 20,
    shortage: 4,
  };
  assert.equal(
    calculationText(late),
    "Stock 0 − needs 4 + on order 20 = 16, 4 not covered in time → suggested 4 (threshold 4)",
  );
});

test("calculation line without needs, covered, kit need, no threshold", () => {
  const plug: ReorderRow = {
    ...row("item", 11, []),
    stock: 3,
    threshold: 4,
    reason: "lowStock",
    onOrder: 2,
    covered: true,
  };
  assert.equal(
    calculationText(plug),
    "Stock 3 + on order 2 = 5 → covered (threshold 4)",
  );
  // Kit need not explained by an order lowers stock; it is needed today.
  const clamp: ReorderRow = {
    ...row("item", 12, [], 2),
    stock: 0,
    kitNeed: 2,
    shortage: 2,
  };
  assert.equal(
    calculationText(clamp),
    "Stock −2 + on order 0 = −2, 2 not covered in time → suggested 2",
  );
});
