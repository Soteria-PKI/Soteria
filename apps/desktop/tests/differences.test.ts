// Tests for Differences rows of a finished PO (SS-259).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  differences,
  differenceText,
  type ReceiptLine,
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
