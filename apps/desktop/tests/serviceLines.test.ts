// Tests for lines of each inventory type on a service (SS-210 S16).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import { lineSources, toEditLines, totals } from "../src/lib/services";
import type { Assembly } from "../src/lib/types/Assembly";
import type { CompleteAssembly } from "../src/lib/types/CompleteAssembly";
import type { CompleteService } from "../src/lib/types/CompleteService";
import type { Item } from "../src/lib/types/Item";
import type { Labour } from "../src/lib/types/Labour";

const labour = (id: number, price: number | null, duration: number | null) =>
  ({ id, sku: `LAB-${id}`, name: `Labour ${id}`, price, duration }) as Labour;
const item = (id: number, price: number | null) =>
  ({ id, sku: `ITM-${id}`, name: `Item ${id}`, price }) as Item;
const assembly = (id: number, price: number | null) =>
  ({ id, sku: `ASM-${id}`, name: `Kit ${id}`, price }) as Assembly;

// Kit 1 has no manual price (calculated 187.97); kit 2 a manual price of 50.
const service = {
  labours: [
    { labour: labour(1, 95, 90), quantity: 1 },
    { labour: labour(2, null, null), quantity: 1 },
  ],
  items: [{ item: item(1, null), quantity: 2 }],
  assemblies: [
    { assembly: assembly(1, null), quantity: 1, effectivePrice: 187.97 },
    { assembly: assembly(2, 50), quantity: 2, effectivePrice: 50 },
  ],
} as CompleteService;

test("assembly without manual price shows its calculated price", () => {
  const kit = toEditLines(service).find(
    (l) => l.kind === "assembly" && l.id === 1,
  );
  assert.equal(kit?.unitPrice, 187.97);
});

test("assembly with manual price shows its manual price", () => {
  const kit = toEditLines(service).find(
    (l) => l.kind === "assembly" && l.id === 2,
  );
  assert.equal(kit?.unitPrice, 50);
});

test("empty labour and item prices count as 0, empty duration as 0", () => {
  const lines = toEditLines(service);
  const freeLabour = lines.find((l) => l.kind === "labour" && l.id === 2);
  const freeItem = lines.find((l) => l.kind === "item");
  assert.deepEqual(
    [freeLabour?.unitPrice, freeLabour?.duration, freeItem?.unitPrice],
    [0, 0, 0],
  );
});

test("lines keep name, sku and table order: labour, items, assemblies", () => {
  assert.deepEqual(
    toEditLines(service).map((l) => [l.kind, l.name, l.sku, l.quantity]),
    [
      ["labour", "Labour 1", "LAB-1", 1],
      ["labour", "Labour 2", "LAB-2", 1],
      ["item", "Item 1", "ITM-1", 2],
      ["assembly", "Kit 1", "ASM-1", 1],
      ["assembly", "Kit 2", "ASM-2", 2],
    ],
  );
});

test("totals of stored lines match Rust calculated price", () => {
  const sums = totals(toEditLines(service));
  assert.equal(sums.labour, 95);
  assert.equal(sums.item, 0);
  assert.ok(Math.abs(sums.assembly - 287.97) < 0.005);
  assert.equal(sums.duration, 90);
});

test("picker offers effective assembly price, not manual price only", () => {
  const kits = [
    {
      assembly: assembly(1, null),
      items: [],
      calculatedPrice: 187.97,
      effectivePrice: 187.97,
      calculatedCost: 109,
    },
  ] as CompleteAssembly[];
  const sources = lineSources([labour(3, 40, 30)], [item(4, 12)], kits);
  assert.deepEqual(
    sources.map((s) => [s.kind, s.id, s.unitPrice, s.duration]),
    [
      ["labour", 3, 40, 30],
      ["item", 4, 12, 0],
      ["assembly", 1, 187.97, 0],
    ],
  );
});

test("picked line equals same line after reload", () => {
  const kits = [
    {
      assembly: assembly(1, null),
      items: [],
      calculatedPrice: 187.97,
      effectivePrice: 187.97,
      calculatedCost: 109,
    },
  ] as CompleteAssembly[];
  const [picked] = lineSources([], [], kits);
  const [stored] = toEditLines({
    ...service,
    labours: [],
    items: [],
    assemblies: [service.assemblies[0]],
  });
  // Same JSON keeps "unsaved changes" check of service page correct.
  assert.equal(
    JSON.stringify({ ...picked, quantity: 1 }),
    JSON.stringify(stored),
  );
});

test("lines of archived records say so; others are active", () => {
  const lines = toEditLines({
    ...service,
    labours: [
      { labour: { ...labour(1, 95, 90), archived: true }, quantity: 1 },
    ],
    items: [{ item: item(1, null), quantity: 2 }],
    assemblies: [
      {
        assembly: { ...assembly(2, 50), archived: true },
        quantity: 1,
        effectivePrice: 50,
      },
    ],
  });
  assert.deepEqual(
    lines.map((l) => [l.kind, l.archived]),
    [
      ["labour", true],
      ["item", false],
      ["assembly", true],
    ],
  );
});
