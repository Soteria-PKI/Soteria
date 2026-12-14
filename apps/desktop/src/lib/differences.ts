// Differences table of a finished purchase order (SS-259).

/** One PO line (item or box) after a receive check. */
export interface ReceiptLine {
  name: string;
  sku: string | null;
  ordered: number;
  /** null on old POs, received before any receive check existed. */
  received: number | null;
}

/** One short or over line. difference = received - ordered. */
export interface DifferenceRow {
  name: string;
  sku: string;
  ordered: number;
  received: number;
  difference: number;
}

/** Only short or over lines; lines with no received quantity are skipped. */
export function differences(lines: ReceiptLine[]): DifferenceRow[] {
  const rows: DifferenceRow[] = [];
  for (const line of lines) {
    if (line.received == null || line.received === line.ordered) continue;
    rows.push({
      name: line.name,
      sku: line.sku ?? "",
      ordered: line.ordered,
      received: line.received,
      difference: line.received - line.ordered,
    });
  }
  return rows;
}

/** Signed table text: "+1", "-2" with U+2212 minus sign in place of "-". */
export function differenceText(difference: number): string {
  return difference > 0 ? `+${difference}` : `\u2212${-difference}`;
}
