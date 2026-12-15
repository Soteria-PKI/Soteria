// Prices of service order lines (SS-266): line discount, total and margin,
// and their texts. Same rules as `service_order_prices.rs`, which gives
// values of each line (`OrderTotals.lines`).
import { formatMoney } from "./services";
import type { LinePrice } from "./types/LinePrice";
import type { OrderTotals } from "./types/OrderTotals";
import type { TaxTotal } from "./types/TaxTotal";

/** Two prices closer than this are equal (PRICE_EPSILON in Rust). */
const PRICE_EPSILON = 0.005;

const cents = (amount: number) => Math.round(amount * 100) / 100;

/**
 * A line as page edits it: frozen values and price in its input. A new line
 * has no frozen values (null) until Rust gives its current ones.
 */
export type EditedLine = {
  price: LinePrice | null;
  /** Unit price input; null while it is empty. */
  unitPrice: number | null;
};

export const priceValid = (unitPrice: number | null) =>
  unitPrice !== null && Number.isFinite(unitPrice) && unitPrice >= 0;

/** Input holds another price than frozen one (any typed price on a new line). */
export const priceEdited = (line: EditedLine) =>
  line.unitPrice !== null &&
  (line.price === null ||
    Math.abs(line.unitPrice - line.price.unitPrice) >= PRICE_EPSILON);

/** "Changed" marker of a saved line: price set by hand, saved or typed now. */
export const priceChanged = (line: EditedLine) =>
  !!line.price?.priceChanged || priceEdited(line);

/** `unitPrice` of save input: only a typed price, else frozen price stays. */
export const unitPriceInput = (line: EditedLine) =>
  priceEdited(line) ? (line.unitPrice ?? undefined) : undefined;

/** Values of a line as Rust resolves them, and quantity on page. */
export type PricedLine = {
  quantity: number | null;
  price: LinePrice;
};

const quantityOf = (line: PricedLine) => line.quantity ?? 0;

/**
 * Dollars off line: amount off each unit, else percent off line. Never more
 * than unit price × quantity, so a line total is never below 0.
 */
export function lineDiscount(line: PricedLine): number {
  const quantity = quantityOf(line);
  const { unitPrice, discountAmount, discountPercent } = line.price;
  const gross = unitPrice * quantity;
  if (discountAmount !== null)
    return cents(Math.min(discountAmount * quantity, gross));
  if (discountPercent !== null)
    return cents(Math.min((gross * discountPercent) / 100, gross));
  return 0;
}

/** Unit price × quantity − discount. */
export const lineTotal = (line: PricedLine) =>
  cents(line.price.unitPrice * quantityOf(line) - lineDiscount(line));

const lineCost = (line: PricedLine) =>
  cents(line.price.unitCost * quantityOf(line));

/** Line total − cost, in dollars. */
export const lineMargin = (line: PricedLine) =>
  cents(lineTotal(line) - lineCost(line));

/** "−$14.99", or `none` without a discount ("—" on a line). */
export const discountText = (amount: number, none = "—") =>
  amount > 0 ? `−${formatMoney(amount)}` : none;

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

/** One row of totals block: label and money text. */
export type TotalsRow = { key: string; label: string; value: string };

/** Subtotal, Discounts, a row per tax, Total: for Totals card and print. */
export const totalsRows = (totals: OrderTotals): TotalsRow[] => [
  { key: "subtotal", label: "Subtotal", value: formatMoney(totals.subtotal) },
  {
    key: "discounts",
    label: "Discounts",
    value: discountText(totals.discounts, formatMoney(0)),
  },
  ...totals.taxes.map((tax) => ({
    key: `tax:${tax.taxClassId}`,
    label: taxLabel(tax),
    value: formatMoney(tax.amount),
  })),
  { key: "total", label: "Total", value: formatMoney(totals.total) },
];
