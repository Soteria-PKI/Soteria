// Tests for Differences rows and CSV export of a finished PO (SS-259).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  differences,
  differencesFileName,
  differenceText,
  type ReceiptLine,
  toCsv,
} from "../src/lib/differences";

const lines: ReceiptLine[] = [
  { name: "Brake pads", sku: "ITM-BRK-001", ordered: 10, received: 8 },
  { name: "Oil filter", sku: "ITM-OIL-002", ordered: 5, received: 5 },
  { name: "Spark plugs (box)", sku: null, ordered: 2, received: 3 },
  { name: "Wiper blade", sku: "ITM-WIP-003", ordered: 4, received: 0 },
];

test("differences keeps only short and over lines", () => {
  assert.deepEqual(differences(lines), [
    {
      name: "Brake pads",
      sku: "ITM-BRK-001",
      ordered: 10,
      received: 8,
      difference: -2,
    },
    {
      name: "Spark plugs (box)",
      sku: "",
      ordered: 2,
      received: 3,
      difference: 1,
    },
    {
      name: "Wiper blade",
      sku: "ITM-WIP-003",
      ordered: 4,
      received: 0,
      difference: -4,
    },
  ]);
});

test("differences skips lines with no received quantity (old POs)", () => {
  const old: ReceiptLine[] = [
    { name: "Brake pads", sku: "ITM-BRK-001", ordered: 10, received: null },
  ];
  assert.deepEqual(differences(old), []);
});

test("differences of a PO received in full is empty", () => {
  assert.deepEqual(differences([lines[1]]), []);
  assert.deepEqual(differences([]), []);
});

test("differenceText shows a sign", () => {
  assert.equal(differenceText(1), "+1");
  assert.equal(differenceText(-2), "\u22122");
});

test("toCsv has BOM, header, comma separator and CRLF line ends", () => {
  const csv = toCsv(differences(lines));
  assert.equal(
    csv,
    "\uFEFFItem,SKU,Ordered,Received,Difference\r\n" +
      "Brake pads,ITM-BRK-001,10,8,-2\r\n" +
      "Spark plugs (box),,2,3,+1\r\n" +
      "Wiper blade,ITM-WIP-003,4,0,-4\r\n",
  );
});

test("toCsv of no rows is header only", () => {
  assert.equal(toCsv([]), "\uFEFFItem,SKU,Ordered,Received,Difference\r\n");
});

test("toCsv quotes fields with commas, quotes and line breaks", () => {
  const csv = toCsv([
    {
      name: 'Bolt 3/8", zinc',
      sku: "A,B",
      ordered: 1,
      received: 2,
      difference: 1,
    },
    {
      name: "Two\nlines",
      sku: "CR\rLF",
      ordered: 3,
      received: 1,
      difference: -2,
    },
  ]);
  const body = csv.split("\r\n").slice(1).join("\r\n");
  assert.equal(
    body,
    '"Bolt 3/8"", zinc","A,B",1,2,+1\r\n' +
      '"Two\nlines","CR\rLF",3,1,-2\r\n',
  );
});

test("toCsv keeps accents as they are", () => {
  const csv = toCsv([
    {
      name: "Pièce détachée",
      sku: "É-1",
      ordered: 1,
      received: 0,
      difference: -1,
    },
  ]);
  assert.ok(csv.includes("Pièce détachée,É-1,1,0,-1\r\n"));
});

test("toCsv puts an apostrophe before formula starts in text cells", () => {
  const row = (name: string, sku: string) => ({
    name,
    sku,
    ordered: 2,
    received: 3,
    difference: 1,
  });
  const csv = toCsv([
    row("=SUM(A1)", "+1"),
    row("-Bolt", "@ref"),
    row("\tTab", "\rCR"),
    row("Plain = name", "A-1"),
  ]);
  const body = csv.split("\r\n").slice(1, -1);
  assert.deepEqual(body, [
    "'=SUM(A1),'+1,2,3,+1",
    "'-Bolt,'@ref,2,3,+1",
    "'\tTab,\"'\rCR\",2,3,+1",
    "Plain = name,A-1,2,3,+1",
  ]);
});

test("toCsv guards text before quoting it", () => {
  const csv = toCsv([
    {
      name: '=HYPERLINK("x","y")',
      sku: "",
      ordered: 1,
      received: 0,
      difference: -1,
    },
  ]);
  assert.ok(csv.endsWith('"\'=HYPERLINK(""x"",""y"")",,1,0,-1\r\n'));
});

test("differencesFileName uses PO number", () => {
  assert.equal(differencesFileName("PO-0042"), "differences-PO-0042.csv");
  assert.equal(differencesFileName(" PO/12:3 "), "differences-PO-12-3.csv");
});
