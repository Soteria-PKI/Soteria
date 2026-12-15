const moneyFormat = new Intl.NumberFormat("en-CA", {
  style: "currency",
  currency: "CAD",
});

/** Formats a price in dollars, such as `$165.00`. */
export function formatMoney(amount: number): string {
  return moneyFormat.format(amount);
}
