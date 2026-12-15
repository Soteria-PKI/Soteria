// Prices of service order lines (SS-266): line discount, total and margin,
// and their texts. Same rules as `service_order_prices.rs`.
import { formatMoney } from "./services";
import type { Discount } from "./types/Discount";
import type { LinePrice } from "./types/LinePrice";
import type { TaxTotal } from "./types/TaxTotal";

/** Two prices closer than this are equal (PRICE_EPSILON in Rust). */
const PRICE_EPSILON = 0.005;

const cents = (amount: number) => Math.round(amount * 100) / 100;

/** Price, cost and discount fields of an item, labour or assembly. */
export type PricedRecord = {
  price: number | null;
  cost: number | null;
  discountId: number | null;
};

/**
 * Values a new line gets when it is saved: current price and cost of its
 * record (empty = 0) and its discount ("Percentage…" type = percent off).
 */
export function currentLinePrice(
  record: PricedRecord,
  discounts: Discount[],
): LinePrice {
  const discount = discounts.find((d) => d.id === record.discountId);
  const amount = discount?.amount ?? null;
  const percent = !!discount?.discountType
    ?.trim()
    .toLowerCase()
    .startsWith("percent");
  return {
    unitPrice: record.price ?? 0,
    unitCost: record.cost ?? 0,
    discountAmount: percent ? null : amount,
    discountPercent: percent ? amount : null,
    priceChanged: false,
    priceEstimated: false,
  };
}

/** A line as the page edits it: frozen values and price in its input. */
export type PricedLine = {
  quantity: number | null;
  price: LinePrice;
  /** Unit price input; null while it is empty. */
  unitPrice: number | null;
};

export const priceValid = (unitPrice: number | null) =>
  unitPrice !== null && Number.isFinite(unitPrice) && unitPrice >= 0;

/** Input holds another price than frozen one. */
export const priceEdited = (line: PricedLine) =>
  line.unitPrice !== null &&
  Math.abs(line.unitPrice - line.price.unitPrice) >= PRICE_EPSILON;

/** "Changed" marker: price set by hand, saved or typed now. */
export const priceChanged = (line: PricedLine) =>
  line.price.priceChanged || priceEdited(line);

/** `unitPrice` of save input: only a typed price, else frozen price stays. */
export const unitPriceInput = (line: PricedLine) =>
  priceEdited(line) ? (line.unitPrice ?? undefined) : undefined;

const priceOf = (line: PricedLine) => line.unitPrice ?? line.price.unitPrice;
const quantityOf = (line: PricedLine) => line.quantity ?? 0;

/** Dollars off line: amount off each unit, else percent off line. */
export function lineDiscount(line: PricedLine): number {
  const quantity = quantityOf(line);
  const { discountAmount, discountPercent } = line.price;
  if (discountAmount !== null) return cents(discountAmount * quantity);
  if (discountPercent !== null)
    return cents((priceOf(line) * quantity * discountPercent) / 100);
  return 0;
}

/** Unit price × quantity − discount. */
export const lineTotal = (line: PricedLine) =>
  cents(priceOf(line) * quantityOf(line) - lineDiscount(line));

export const lineCost = (line: PricedLine) =>
  cents(line.price.unitCost * quantityOf(line));

/** Line total − cost, in dollars. */
export const lineMargin = (line: PricedLine) =>
  cents(lineTotal(line) - lineCost(line));

/** "−$14.99", or "—" when no discount. */
export const discountText = (amount: number) =>
  amount > 0 ? `−${formatMoney(amount)}` : "—";

/** Totals row: "−$14.99", or "$0.00". */
export const discountsText = (amount: number) =>
  amount > 0 ? `−${formatMoney(amount)}` : formatMoney(0);

/** Negative money with a true minus sign: "−$5.00". */
export const moneyText = (amount: number) =>
  amount < 0 ? `−${formatMoney(-amount)}` : formatMoney(amount);

const rate = new Intl.NumberFormat("en-CA", { maximumFractionDigits: 3 });
const percent = new Intl.NumberFormat("en-CA", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});

/** "GST 5 %", "QST 9.975 %". */
export const taxLabel = (tax: TaxTotal) =>
  `${tax.name} ${rate.format(tax.rate)} %`;

/** "43.2 %", or "—" without a margin base. */
export const percentText = (value: number | null) =>
  value === null ? "—" : `${percent.format(value)} %`;
