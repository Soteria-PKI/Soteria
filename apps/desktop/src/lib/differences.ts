// Differences table of a finished purchase order (SS-259): rows, CSV text and
// CSV file name.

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

const BOM = "\uFEFF";
const CSV_HEADER = ["Item", "SKU", "Ordered", "Received", "Difference"];

// RFC 4180: a field with a quote, comma or line break goes in quotes, and each
// quote inside it is written 2 times.
function csvField(value: string): string {
  if (/[",\r\n]/.test(value)) return `"${value.replaceAll('"', '""')}"`;
  return value;
}

// Excel runs a cell that starts with = + - @ (or tab, CR) as a formula; an
// apostrophe in front keeps an item name or SKU as text.
function textCell(value: string): string {
  return /^[=+\-@\t\r]/.test(value) ? `'${value}` : value;
}

/**
 * CSV text: comma separator, CRLF line ends, UTF-8 byte order mark so that
 * Excel shows accents. Difference has an ASCII sign ("+1", "-2"), so that
 * Excel reads it as a number.
 */
export function toCsv(rows: DifferenceRow[]): string {
  const lines = [CSV_HEADER.join(",")];
  for (const row of rows) {
    const signed = row.difference > 0
      ? `+${row.difference}`
      : `${row.difference}`;
    const fields = [
      textCell(row.name),
      textCell(row.sku),
      `${row.ordered}`,
      `${row.received}`,
      signed,
    ];
    lines.push(fields.map(csvField).join(","));
  }
  return BOM + lines.join("\r\n") + "\r\n";
}

/** "differences-<po number>.csv"; characters not valid in file names become "-". */
export function differencesFileName(poNumber: string): string {
  const safe = poNumber.trim().replace(/[\\/:*?"<>|]/g, "-");
  return `differences-${safe}.csv`;
}
