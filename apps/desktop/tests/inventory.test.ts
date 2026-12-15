// Tests for inventory list rows, search, low stock, Tags filter (SS-262) and
// form rules (SS-210).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  assemblyDetails,
  boxDetails,
  countByTab,
  emptyForm,
  FORM_FIELDS,
  hasAnyTag,
  type InventoryForm,
  type InventoryRow,
  type InventoryType,
  isFormValid,
  lineQuantityError,
  matchingRows,
  MAX_LINE_QUANTITY,
  rowKey,
  rowsOfTab,
  sortRows,
  stockStatus,
  tagsByRow,
  toRow,
  TYPE_TONE,
  validateForm,
} from "../src/lib/inventory";
import type { TagWithLinks } from "../src/lib/types/TagWithLinks";

// Inventory rows of db/data_test.sql: [id, sku, name, stock].
const DATA: Record<InventoryType, [number, string, string, number | null][]> = {
  item: [
    [1, "ITM-BRK-001", "Ceramic Brake Pad Set", 24],
    [2, "ITM-OIL-001", "Synthetic Motor Oil 5W30", 40],
    [3, "ITM-FLT-001", "Engine Air Filter", 18],
    [4, "ITM-BAT-001", "12V Automotive Battery", 10],
    [5, "ITM-SPK-001", "Iridium Spark Plug", 50],
    [6, "ITM-BRK-002", "Front Brake Rotor", 12],
    [7, "ITM-BRK-003", "DOT 4 Brake Fluid 1L", 30],
    [8, "ITM-OIL-002", "Spin-On Oil Filter", 36],
    [9, "ITM-BAT-002", "Battery Terminal Kit", 15],
    [10, "ITM-SPK-002", "Ignition Coil Pack", 8],
    [11, "ITM-WIP-001", "Wiper Blade Pair", 2],
    [12, "ITM-CAB-001", "Cabin Air Filter", 0],
  ],
  box: [
    [1, "BOX-BRK-001", "Brake Pad 4-Pack", 5],
    [2, "BOX-OIL-001", "Oil Change Bundle", 12],
    [3, "BOX-FLT-001", "Filter Maintenance Pack", 8],
    [4, "BOX-BAT-001", "Battery Service Pack", 4],
    [5, "BOX-SPK-001", "Spark Plug 4-Pack", 10],
    [6, "BOX-WIP-001", "Wiper Blade 5-Pack", 1],
  ],
  labour: [
    [1, "LAB-BRK-001", "Brake Pad Replacement", null],
    [2, "LAB-OIL-001", "Oil Change Labour", null],
    [3, "LAB-SUS-001", "Suspension Installation", null],
    [4, "LAB-ELE-001", "Battery Installation", null],
    [5, "LAB-ENG-001", "Engine Tune-Up Labour", null],
    [6, "LAB-TIR-001", "Tire Rotation", null],
    [7, "LAB-BRK-002", "Brake Fluid Flush", null],
  ],
  assembly: [
    [1, "ASM-BRK-001", "Front Brake Kit", 2],
    [2, "ASM-ENG-001", "Oil Change Kit", null],
    [3, "ASM-SUS-001", "Front Suspension Kit", 0],
    [4, "ASM-ELE-001", "Battery Service Kit", null],
    [5, "ASM-ENG-002", "Engine Tune-Up Kit", null],
    [6, "ASM-WIP-001", "Wiper Service Kit", null],
  ],
};

// Thresholds of db/data_test.sql (SS-210 updates, frame "Low stock only" 243:9686).
const LOW_STOCK_AT: Record<string, number> = {
  "12V Automotive Battery": 10,
  "Ignition Coil Pack": 10,
  "Cabin Air Filter": 5,
  "Wiper Blade Pair": 4,
  "Battery Service Pack": 4,
  "Wiper Blade 5-Pack": 2,
  "Front Brake Kit": 2,
  "Front Suspension Kit": 1,
  "Ceramic Brake Pad Set": 10,
  "Brake Pad 4-Pack": 3,
};

const ROWS: InventoryRow[] = (
  ["item", "box", "labour", "assembly"] as InventoryType[]
).flatMap((type) =>
  DATA[type].map(([id, sku, name, quantity]) =>
    toRow(type, {
      id,
      sku,
      name,
      cost: null,
      price: null,
      quantity,
      lowStockAt: LOW_STOCK_AT[name] ?? null,
    }),
  ),
);

const row = (
  quantity: number | null,
  lowStockAt: number | null,
): InventoryRow =>
  toRow("item", {
    id: 1,
    sku: "X",
    name: "x",
    cost: null,
    price: null,
    quantity,
    lowStockAt,
  });

const form = (values: Partial<InventoryForm>): InventoryForm => ({
  ...emptyForm(),
  ...values,
});

test("row key holds type and id, because ids repeat across tables", () => {
  assert.equal(rowKey("box", 3), "box-3");
  assert.equal(new Set(ROWS.map((r) => r.key)).size, ROWS.length);
});

test("type pill tones follow design system", () => {
  assert.deepEqual(TYPE_TONE, {
    item: "awaiting",
    box: "progress",
    labour: "completed",
    assembly: "type-violet",
  });
});

test("rows accept records without stock fields", () => {
  const labour = toRow("labour", {
    id: 1,
    sku: "L",
    name: "l",
    cost: 1,
    price: 2,
  });
  assert.equal(labour.quantity, null);
  assert.equal(labour.lowStockAt, null);
  const assembly = toRow("assembly", {
    id: 1,
    sku: "A",
    name: "a",
    cost: 1,
    price: 2,
  });
  assert.equal(assembly.quantity, 0);
});

test("box details name item inside", () => {
  const names = new Map([[1, "Ceramic Brake Pad Set"]]);
  assert.equal(
    boxDetails({ containedItemId: 1, containedQuantity: 4 }, names),
    "4 × Ceramic Brake Pad Set",
  );
  assert.equal(
    boxDetails({ containedItemId: null, containedQuantity: null }, names),
    null,
  );
});

test("assembly details give one entry per line", () => {
  assert.deepEqual(
    assemblyDetails([
      { item: { name: "Ceramic Brake Pad Set" }, quantity: 4 },
      { item: { name: "Front Brake Rotor" }, quantity: 2 },
    ]),
    ["4 × Ceramic Brake Pad Set", "2 × Front Brake Rotor"],
  );
  assert.deepEqual(assemblyDetails([]), []);
});

test("low stock at or below threshold, any stock below zero, none without threshold", () => {
  assert.equal(stockStatus(row(5, 5)), "low");
  assert.equal(stockStatus(row(4, 5)), "low");
  assert.equal(stockStatus(row(6, 5)), null);
  assert.equal(stockStatus(row(0, null)), null);
  assert.equal(stockStatus(row(-1, null)), "below-zero");
  assert.equal(stockStatus(row(-1, 5)), "below-zero");
  assert.equal(
    stockStatus(
      toRow("labour", { id: 1, sku: "L", name: "l", cost: 0, price: 0 }),
    ),
    null,
  );
});

test('search "brake" counts: All 7, Items 3, Boxes 1, Assemblies 1, Labour 2', () => {
  const found = matchingRows(ROWS, "brake", false);
  assert.deepEqual(
    countByTab(found),
    new Map([
      ["all", 7],
      ["item", 3],
      ["box", 1],
      ["assembly", 1],
      ["labour", 2],
    ]),
  );
  assert.deepEqual(
    sortRows(found).map((r) => r.name),
    [
      "Brake Fluid Flush",
      "Brake Pad 4-Pack",
      "Brake Pad Replacement",
      "Ceramic Brake Pad Set",
      "DOT 4 Brake Fluid 1L",
      "Front Brake Kit",
      "Front Brake Rotor",
    ],
  );
  assert.equal(rowsOfTab(found, "labour").length, 2);
});

test("search ignores case and spaces, matches SKU, and finds nothing for caliper", () => {
  assert.equal(matchingRows(ROWS, "  BRAKE ", false).length, 7);
  assert.equal(matchingRows(ROWS, "asm-wip", false).length, 1);
  assert.equal(matchingRows(ROWS, "caliper", false).length, 0);
  assert.equal(matchingRows(ROWS, "", false).length, ROWS.length);
});

test("search is fuzzy: a typo, words in any order", () => {
  assert.equal(matchingRows(ROWS, "brkae", false).length, 7);
  assert.deepEqual(
    matchingRows(ROWS, "kit brake", false).map((r) => r.name),
    ["Front Brake Kit"],
  );
});

test('"Low stock only" counts: All 8, Items 4, Boxes 2, Assemblies 2, Labour 0', () => {
  const low = matchingRows(ROWS, "", true);
  assert.deepEqual(
    countByTab(low),
    new Map([
      ["all", 8],
      ["item", 4],
      ["box", 2],
      ["assembly", 2],
      ["labour", 0],
    ]),
  );
});

test('"Low stock only" with a search keeps rows that match both', () => {
  assert.deepEqual(
    matchingRows(ROWS, "brake", true).map((r) => r.name),
    ["Front Brake Kit"],
  );
});

test('archived rows show only with "Show archived", and tab counts follow', () => {
  const rows = ROWS.map((r) =>
    r.key === "item-1" || r.key === "assembly-1" ? { ...r, archived: true } : r,
  );
  assert.equal(toRow("item", { ...ROWS[0], archived: true }).archived, true);
  assert.equal(ROWS[0].archived, false);
  const hidden = matchingRows(rows, "brake", false);
  assert.deepEqual(
    countByTab(hidden),
    new Map([
      ["all", 5],
      ["item", 2],
      ["box", 1],
      ["assembly", 0],
      ["labour", 2],
    ]),
  );
  const shown = matchingRows(rows, "brake", false, [], true);
  assert.equal(shown.length, 7);
  assert.deepEqual(
    shown.filter((r) => r.archived).map((r) => r.name),
    ["Ceramic Brake Pad Set", "Front Brake Kit"],
  );
});

const VALID: Record<InventoryType, Partial<InventoryForm>> = {
  item: { name: "Pad", sku: "P-1" },
  box: { name: "Pads", sku: "B-1", containedItemId: 1, containedQuantity: 4 },
  labour: { name: "Fit", sku: "L-1", duration: 30 },
  assembly: { name: "Kit", sku: "A-1" },
};

test("each type is valid with only its required fields", () => {
  for (const type of Object.keys(VALID) as InventoryType[]) {
    assert.deepEqual(validateForm(type, form(VALID[type])), {}, type);
    assert.ok(isFormValid(type, form(VALID[type])), type);
  }
});

test("empty optional fields never give an error", () => {
  for (const type of Object.keys(VALID) as InventoryType[]) {
    const errors = validateForm(type, form(VALID[type]));
    for (const field of FORM_FIELDS[type].optional)
      assert.equal(errors[field], undefined);
  }
  assert.deepEqual(
    validateForm("item", form({ ...VALID.item, price: Number.NaN })),
    {},
  );
});

test("name and SKU are required on all 4 types", () => {
  for (const type of Object.keys(VALID) as InventoryType[]) {
    const errors = validateForm(
      type,
      form({ ...VALID[type], name: " ", sku: "" }),
    );
    assert.equal(errors.name, "Enter a name.");
    assert.equal(errors.sku, "Enter a SKU.");
  }
});

test("box needs item inside and 1 or more items per box", () => {
  const errors = validateForm("box", form({ name: "B", sku: "B" }));
  assert.equal(errors.containedItemId, "Choose an item.");
  assert.equal(errors.containedQuantity, "Enter 1 or more.");
  for (const containedQuantity of [0, 1.5, -2]) {
    assert.equal(
      validateForm("box", form({ ...VALID.box, containedQuantity }))
        .containedQuantity,
      "Enter 1 or more.",
    );
  }
});

test("labour needs a duration of 1 minute or more", () => {
  for (const duration of [null, 0, 2.5]) {
    assert.equal(
      validateForm("labour", form({ ...VALID.labour, duration })).duration,
      "Enter a duration of 1 minute or more.",
    );
  }
});

test("typed prices and costs must be 0 or more", () => {
  assert.ok(validateForm("item", form({ ...VALID.item, price: -1 })).price);
  assert.ok(validateForm("box", form({ ...VALID.box, cost: -0.01 })).cost);
  assert.ok(
    validateForm("assembly", form({ ...VALID.assembly, price: -5 })).price,
  );
  assert.deepEqual(
    validateForm("item", form({ ...VALID.item, price: 0, cost: 0 })),
    {},
  );
});

test("typed prices and costs have at most 2 decimals", () => {
  for (const value of [89.99, 0.5, 10, 0.01, 1234567.89]) {
    assert.deepEqual(
      validateForm(
        "labour",
        form({ ...VALID.labour, price: value, cost: value }),
      ),
      {},
      String(value),
    );
  }
  for (const value of [1.005, 12.345, 0.001, 0.0000001]) {
    const errors = validateForm(
      "item",
      form({ ...VALID.item, price: value, cost: value }),
    );
    assert.equal(
      errors.price,
      "Enter a price such as 89.99, or leave the field empty.",
      String(value),
    );
    assert.equal(
      errors.cost,
      "Enter a cost such as 55.00, or leave the field empty.",
      String(value),
    );
  }
  assert.ok(
    validateForm("assembly", form({ ...VALID.assembly, price: 19.999 })).price,
  );
});

test("typed stock is a whole number, threshold a whole number 0 or more", () => {
  assert.ok(
    validateForm("item", form({ ...VALID.item, quantity: 1.5 })).quantity,
  );
  assert.deepEqual(
    validateForm("item", form({ ...VALID.item, quantity: -3 })),
    {},
  );
  assert.ok(
    validateForm("box", form({ ...VALID.box, lowStockAt: -1 })).lowStockAt,
  );
  assert.ok(
    validateForm("assembly", form({ ...VALID.assembly, lowStockAt: 2.5 }))
      .lowStockAt,
  );
  assert.deepEqual(
    validateForm("assembly", form({ ...VALID.assembly, lowStockAt: 0 })),
    {},
  );
});

test("fields of other types are not checked", () => {
  assert.deepEqual(
    validateForm(
      "item",
      form({ ...VALID.item, duration: 0, containedQuantity: 0 }),
    ),
    {},
  );
  assert.deepEqual(
    validateForm("assembly", form({ ...VALID.assembly, cost: -1 })),
    {},
  );
  assert.equal(FORM_FIELDS.labour.optional.includes("quantity"), false);
});

test("assembly line quantity is 1 or more", () => {
  assert.equal(lineQuantityError(1), null);
  assert.equal(lineQuantityError(0), "Enter 1 or more.");
  assert.equal(lineQuantityError(null), "Enter 1 or more.");
});

test("assembly line quantity is 1000000 or less, same as Rust", () => {
  assert.equal(MAX_LINE_QUANTITY, 1000000);
  assert.equal(lineQuantityError(MAX_LINE_QUANTITY), null);
  assert.equal(
    lineQuantityError(MAX_LINE_QUANTITY + 1),
    "Enter 1000000 or less.",
  );
  assert.equal(lineQuantityError(1.5), "Enter 1 or more.");
});

// ----- Tags filter and tag search (SS-262) -----

// Tags of db/data_test.sql, as read_tags gives them (by name).
const TAGS: TagWithLinks[] = [
  {
    id: 2,
    name: "Brake",
    items: [1, 6, 7],
    itemBoxes: [1],
    labour: [1],
    assemblies: [1],
  },
  {
    id: 3,
    name: "Electrical",
    items: [4, 9],
    itemBoxes: [4],
    labour: [4],
    assemblies: [4],
  },
  {
    id: 1,
    name: "Engine",
    items: [2, 3, 5, 10],
    itemBoxes: [2, 3, 5],
    labour: [2, 5],
    assemblies: [1, 2, 5],
  },
  {
    id: 5,
    name: "Maintenance",
    items: [1, 2, 3, 4, 5, 8],
    itemBoxes: [1, 2, 3, 4, 5],
    labour: [1, 2, 3, 4, 5],
    assemblies: [1, 2, 3, 4, 5],
  },
  {
    id: 4,
    name: "Suspension",
    items: [],
    itemBoxes: [],
    labour: [3],
    assemblies: [3],
  },
];

const TAGS_OF_ROW = tagsByRow(TAGS);
const TAGGED: InventoryRow[] = ROWS.map((r) => ({
  ...r,
  tags: TAGS_OF_ROW.get(r.key) ?? [],
}));

test("rows without tags have an empty tag list", () => {
  assert.deepEqual(row(1, null).tags, []);
  assert.deepEqual(TAGGED.find((r) => r.key === "assembly-1")?.tags, [
    "Brake",
    "Engine",
    "Maintenance",
  ]);
});

test("Tags filter shows a row with any picked tag; counts follow it", () => {
  const found = matchingRows(TAGGED, "", false, ["brake", " ELECTRICAL "]);
  assert.deepEqual(
    countByTab(found),
    new Map([
      ["all", 11],
      ["item", 5],
      ["box", 2],
      ["assembly", 2],
      ["labour", 2],
    ]),
  );
  assert.deepEqual(
    countByTab(matchingRows(TAGGED, "", false, ["Suspension"])),
    new Map([
      ["all", 2],
      ["item", 0],
      ["box", 0],
      ["assembly", 1],
      ["labour", 1],
    ]),
  );
  assert.equal(matchingRows(TAGGED, "", false, []).length, ROWS.length);
  assert.equal(hasAnyTag(TAGGED[0], []), true);
});

test('Tags filter with "Low stock only" and search keeps rows that match all', () => {
  assert.deepEqual(
    countByTab(matchingRows(TAGGED, "", true, ["Brake", "Electrical"])),
    new Map([
      ["all", 3],
      ["item", 1],
      ["box", 1],
      ["assembly", 1],
      ["labour", 0],
    ]),
  );
  assert.deepEqual(
    sortRows(matchingRows(TAGGED, "kit", false, ["Electrical"])).map(
      (r) => r.name,
    ),
    ["Battery Service Kit", "Battery Terminal Kit"],
  );
  assert.equal(
    rowsOfTab(matchingRows(TAGGED, "", false, ["Engine"]), "labour").length,
    2,
  );
});

test("search matches tag names, also with a typo", () => {
  assert.equal(matchingRows(ROWS, "electrical", false).length, 0);
  assert.deepEqual(
    countByTab(matchingRows(TAGGED, "electrical", false)),
    new Map([
      ["all", 5],
      ["item", 2],
      ["box", 1],
      ["assembly", 1],
      ["labour", 1],
    ]),
  );
  assert.equal(
    matchingRows(TAGGED, "maintenace", false).length,
    matchingRows(TAGGED, "", false, ["Maintenance"]).length,
  );
});
