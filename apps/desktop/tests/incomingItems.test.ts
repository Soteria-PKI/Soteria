// Tests for the logic of the "Incoming Items" page (SS-228).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  arrivalText,
  type CompleteOrderData,
  daysBetween,
  findIncomingItems,
  linesFromCompleteOrders,
  linesFromSimpleOrders,
  type ProductData,
  type SimpleOrderData,
} from "../src/lib/incomingItems";

const TODAY = "2026-11-10";

const vendors = [
  { id: 1, name: "AutoParts Montreal" },
  { id: 2, name: "Canadian Auto Supply" },
];

const brakePads: ProductData = {
  id: 1,
  name: "Ceramic Brake Pad Set",
  sku: "ITM-BRK-001",
  quantity: 24,
};

const oilBundle: ProductData = {
  id: 2,
  name: "Oil Change Bundle",
  sku: "BOX-OIL-001",
  quantity: 12,
};

const order = (
  id: number,
  arrivalDate: string | null,
  vendorId: number | null = null,
) => ({
  id,
  orderId: `PO-2026-00${id}`,
  name: `Order ${id}`,
  vendorId,
  orderDate: "2026-11-01",
  arrivalDate,
});

// Purchase orders of main: text status and one product per order.
const simple = (
  id: number,
  status: string | null,
  arrivalDate: string | null,
  itemId: number | null,
  itemBoxId: number | null,
  vendorId: number | null = null,
): SimpleOrderData => ({
  ...order(id, arrivalDate, vendorId),
  status,
  itemId,
  itemBoxId,
});

const fromSimple = (orders: SimpleOrderData[]) =>
  findIncomingItems(
    linesFromSimpleOrders(orders, [brakePads], [oilBundle]),
    vendors,
    TODAY,
  );

// Purchase orders of SS-212: status id and several lines per order.
const statuses = [
  { id: 1, name: "Pending" },
  { id: 2, name: "In Transit" },
  { id: 3, name: "Finished" },
];

const complete = (
  id: number,
  statusId: number,
  arrivalDate: string | null,
  items: ProductData[],
  itemBoxes: ProductData[],
): CompleteOrderData => ({
  purchaseOrder: { ...order(id, arrivalDate), statusId },
  items: items.map((item) => ({ item, quantity: 6 })),
  itemBoxes: itemBoxes.map((itemBox) => ({ itemBox, quantity: 2 })),
});

const fromComplete = (orders: CompleteOrderData[]) =>
  findIncomingItems(linesFromCompleteOrders(orders, statuses), vendors, TODAY);

test("finished purchase orders are not incoming", () => {
  assert.equal(
    fromSimple([simple(1, "Finished", "2026-11-05", 1, null)]).length,
    0,
  );
  assert.equal(
    fromComplete([complete(1, 3, "2026-11-05", [brakePads], [])]).length,
    0,
  );
});

test("simple orders are linked to their item, item box and vendor", () => {
  const result = fromSimple([
    simple(1, "In Transit", "2026-11-20", 1, null, 1),
    simple(2, "Pending", "2026-11-25", null, 2, 2),
  ]);

  assert.equal(result.length, 2);
  assert.equal(result[0].productName, "Ceramic Brake Pad Set");
  assert.equal(result[0].productType, "Item");
  assert.equal(result[0].sku, "ITM-BRK-001");
  assert.equal(result[0].currentStock, 24);
  assert.equal(result[0].vendorName, "AutoParts Montreal");
  assert.equal(result[1].productName, "Oil Change Bundle");
  assert.equal(result[1].productType, "Box");
  assert.equal(result[1].vendorName, "Canadian Auto Supply");
});

test("the old boxId name of the column still works", () => {
  const oldOrder: SimpleOrderData = {
    ...simple(1, "Pending", "2026-11-25", null, null),
    boxId: 2,
  };
  assert.equal(fromSimple([oldOrder])[0].productName, "Oil Change Bundle");
});

test("complete orders give one incoming item per line", () => {
  const result = fromComplete([
    complete(4, 2, "2026-11-20", [brakePads], [oilBundle]),
  ]);

  assert.equal(result.length, 2);
  assert.deepEqual(
    result.map((incoming) => [incoming.productName, incoming.quantityOrdered]),
    [
      ["Ceramic Brake Pad Set", 6],
      ["Oil Change Bundle", 2],
    ],
  );
  assert.equal(result[0].status, "In Transit");
  assert.equal(result[0].state, "in-transit");
  assert.notEqual(result[0].key, result[1].key);
  assert.equal(result[0].orderId, 4);
});

test("arrival state depends on the status and the date", () => {
  const result = fromSimple([
    simple(1, "In Transit", "2026-11-20", 1, null),
    simple(2, "Pending", "2026-11-25", 1, null),
    simple(3, "In Transit", "2026-11-01", 1, null),
  ]);

  assert.deepEqual(
    result.map((incoming) => incoming.state),
    ["overdue", "in-transit", "pending"],
  );
  assert.equal(result[0].daysUntilArrival, -9);
  assert.equal(result[1].daysUntilArrival, 10);
});

test("orders without an arrival date come last", () => {
  const result = fromSimple([
    simple(1, "Pending", null, 1, null),
    simple(2, "In Transit", "2026-12-01", 1, null),
  ]);

  assert.deepEqual(
    result.map((incoming) => incoming.orderNumber),
    ["PO-2026-002", "PO-2026-001"],
  );
  assert.equal(result[1].daysUntilArrival, null);
});

test("an order without a product still shows its name", () => {
  const [fromOldOrder] = fromSimple([
    simple(1, "Pending", "2026-11-20", null, null),
  ]);
  const [fromNewOrder] = fromComplete([complete(1, 1, "2026-11-20", [], [])]);

  for (const incoming of [fromOldOrder, fromNewOrder]) {
    assert.equal(incoming.productName, "Order 1");
    assert.equal(incoming.productType, null);
    assert.equal(incoming.currentStock, null);
  }
});

test("days and arrival text", () => {
  assert.equal(daysBetween("2026-11-10", "2026-11-13"), 3);
  assert.equal(daysBetween("2026-11-10", "2026-11-09"), -1);
  // Across the end of daylight saving time (November 1st, 2026)
  assert.equal(daysBetween("2026-10-31", "2026-11-02"), 2);

  assert.equal(arrivalText(null), "No arrival date yet");
  assert.equal(arrivalText(0), "Today");
  assert.equal(arrivalText(1), "Tomorrow");
  assert.equal(arrivalText(5), "In 5 days");
  assert.equal(arrivalText(-1), "1 day late");
  assert.equal(arrivalText(-4), "4 days late");
});
