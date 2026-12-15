// Tests for prices of service order lines (SS-266).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  currentLinePrice,
  discountText,
  discountsText,
  lineDiscount,
  lineMargin,
  lineTotal,
  moneyText,
  percentText,
  priceChanged,
  priceValid,
  taxLabel,
  unitPriceInput,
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

const line = (
  quantity: number | null,
  price: LinePrice,
  unitPrice: number | null = price.unitPrice,
): PricedLine => ({ quantity, price, unitPrice });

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

test("typed price counts and marks line changed", () => {
  const l = line(1, frozen(), 12.5);
  assert.equal(lineTotal(l), 12.5);
  assert.equal(priceChanged(l), true);
  assert.equal(unitPriceInput(l), 12.5);
});

test("same or empty price keeps frozen price", () => {
  assert.equal(unitPriceInput(line(1, frozen(), 10.001)), undefined);
  assert.equal(unitPriceInput(line(1, frozen(), null)), undefined);
  assert.equal(priceChanged(line(1, frozen(), 10)), false);
  assert.equal(priceChanged(line(1, frozen({ priceChanged: true }))), true);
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

test("current price uses discount type", () => {
  const discounts = [
    { id: 1, discountType: "Percentage", amount: 15 },
    { id: 2, discountType: "Fixed", amount: 2 },
  ];
  const record = { price: 20, cost: null, discountId: 1 };
  assert.deepEqual(
    currentLinePrice(record, discounts),
    frozen({
      unitPrice: 20,
      unitCost: 0,
      discountPercent: 15,
    }),
  );
  assert.equal(
    currentLinePrice({ ...record, discountId: 2 }, discounts).discountAmount,
    2,
  );
  assert.equal(
    currentLinePrice({ price: null, cost: 3, discountId: 9 }, discounts)
      .unitPrice,
    0,
  );
});

test("texts use true minus sign, em dash and spaced percent", () => {
  assert.equal(discountText(14.99), "−$14.99");
  assert.equal(discountText(0), "—");
  assert.equal(discountsText(0), "$0.00");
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
