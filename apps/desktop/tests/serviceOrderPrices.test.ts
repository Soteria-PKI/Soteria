// Tests for prices of service order lines (SS-266).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  discountText,
  lineDiscount,
  lineMargin,
  lineTotal,
  moneyText,
  percentText,
  priceChanged,
  priceValid,
  taxLabel,
  totalsRows,
  unitPriceInput,
  type EditedLine,
  type PricedLine,
} from "../src/lib/serviceOrderPrices";
import type { LinePrice } from "../src/lib/types/LinePrice";

const frozen = (values: Partial<LinePrice> = {}): LinePrice => ({
  unitPrice: 10,
  unitCost: 4,
  discountAmount: null,
  discountPercent: null,
  priceChanged: false,
  priceEstimated: false,
  ...values,
});

const line = (quantity: number | null, price: LinePrice): PricedLine => ({
  quantity,
  price,
});

const edited = (
  price: LinePrice | null,
  unitPrice: number | null = price?.unitPrice ?? null,
): EditedLine => ({ price, unitPrice });

test("amount discount is taken off each unit", () => {
  const l = line(2, frozen({ discountAmount: 1 }));
  assert.equal(lineDiscount(l), 2);
  assert.equal(lineTotal(l), 18);
  assert.equal(lineMargin(l), 10);
});

test("percent discount is taken off line and rounded to cents", () => {
  // Mockup: 4 × $24.99 with 15 % off = −$14.99, total $84.97.
  const l = line(
    4,
    frozen({ unitPrice: 24.99, unitCost: 12, discountPercent: 15 }),
  );
  assert.equal(lineDiscount(l), 14.99);
  assert.equal(lineTotal(l), 84.97);
  assert.equal(lineMargin(l), 36.97);
});

test("typed price is sent and marks line changed", () => {
  const l = edited(frozen(), 12.5);
  assert.equal(priceChanged(l), true);
  assert.equal(unitPriceInput(l), 12.5);
});

test("same or empty price keeps frozen price", () => {
  assert.equal(unitPriceInput(edited(frozen(), 10.001)), undefined);
  assert.equal(unitPriceInput(edited(frozen(), null)), undefined);
  assert.equal(priceChanged(edited(frozen(), 10)), false);
  assert.equal(priceChanged(edited(frozen({ priceChanged: true }))), true);
});

test("new line sends only a typed price", () => {
  assert.equal(unitPriceInput(edited(null)), undefined);
  assert.equal(unitPriceInput(edited(null, 7)), 7);
});

test("price must be a number of at least 0", () => {
  assert.equal(priceValid(0), true);
  assert.equal(priceValid(null), false);
  assert.equal(priceValid(-1), false);
  assert.equal(priceValid(Number.NaN), false);
});

test("empty quantity gives 0", () => {
  assert.equal(lineTotal(line(null, frozen())), 0);
});

test("texts use true minus sign, em dash and spaced percent", () => {
  assert.equal(discountText(14.99), "−$14.99");
  assert.equal(discountText(0), "—");
  assert.equal(discountText(0, "$0.00"), "$0.00");
  assert.equal(moneyText(-5), "−$5.00");
  assert.equal(percentText(43.2154), "43.2 %");
  assert.equal(percentText(null), "—");
  assert.equal(
    taxLabel({ taxClassId: 1, name: "QST", rate: 9.975, amount: 0 }),
    "QST 9.975 %",
  );
  assert.equal(
    taxLabel({ taxClassId: 2, name: "GST", rate: 5, amount: 0 }),
    "GST 5 %",
  );
});

test("totals rows: subtotal, discounts, a row per tax, total", () => {
  const rows = totalsRows({
    subtotal: 100,
    discounts: 0,
    taxes: [{ taxClassId: 1, name: "GST", rate: 5, amount: 0 }],
    total: 100,
    totalCost: 0,
    margin: 0,
    marginPercent: null,
    lines: [],
  });
  assert.deepEqual(
    rows.map((row) => [row.label, row.value]),
    [
      ["Subtotal", "$100.00"],
      ["Discounts", "$0.00"],
      ["GST 5 %", "$0.00"],
      ["Total", "$100.00"],
    ],
  );
});

test("discount is capped at line total, as in Rust", () => {
  // $25 off a $10 item, 2 units: 20 off, line at 0.
  const amount = line(2, frozen({ discountAmount: 25 }));
  assert.equal(lineDiscount(amount), 20);
  assert.equal(lineTotal(amount), 0);
  const percent = line(1, frozen({ unitPrice: 30, discountPercent: 150 }));
  assert.equal(lineDiscount(percent), 30);
  assert.equal(lineTotal(percent), 0);
});
