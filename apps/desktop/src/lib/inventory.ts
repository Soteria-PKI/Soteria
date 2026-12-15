// Inventory (SS-210): list rows, search, low stock, tags (SS-262) and form
// rules of items, boxes, labour and assemblies.

import { fuzzyMatch } from "./fuzzy";
import { tabCounts } from "./helper/listCounts";
import { formatDuration } from "./services";
import type { TagOwner } from "./types/TagOwner";
import type { TagWithLinks } from "./types/TagWithLinks";

export type InventoryType = "item" | "box" | "labour" | "assembly";

/** Order of type tabs in list Filter bar (after "All"). */
export const INVENTORY_TYPES: InventoryType[] = [
  "item",
  "box",
  "assembly",
  "labour",
];

export const TYPE_LABEL: Record<InventoryType, string> = {
  item: "Item",
  box: "Box",
  labour: "Labour",
  assembly: "Assembly",
};

export const TAB_LABEL: Record<InventoryType, string> = {
  item: "Items",
  box: "Boxes",
  labour: "Labour",
  assembly: "Assemblies",
};

export type PillTone = "awaiting" | "progress" | "completed" | "type-violet";

export const TYPE_TONE: Record<InventoryType, PillTone> = {
  item: "awaiting",
  box: "progress",
  labour: "completed",
  assembly: "type-violet",
};

export const editPath = (type: InventoryType, id: number) =>
  `/inventory/${type}/${id}`;
export const newPath = (type: InventoryType) => `/inventory/new?type=${type}`;

// ----- List rows -----

/**
 * Fields that Item, ItemBox, Labour and Assembly share. `quantity` and
 * `lowStockAt` are optional: labour has neither, and older generated types
 * do not have them yet.
 */
export type InventoryRecord = {
  id: number;
  sku: string | null;
  name: string;
  cost: number | null;
  price: number | null;
  quantity?: number | null;
  lowStockAt?: number | null;
  archived?: boolean;
};

export type InventoryRow = {
  /** Unique across all 4 tables, because ids repeat between them. */
  key: string;
  type: InventoryType;
  id: number;
  sku: string | null;
  name: string;
  price: number | null;
  cost: number | null;
  /** Stock; null for labour. An empty stock counts as 0. */
  quantity: number | null;
  /** Low-stock threshold; null = no threshold. */
  lowStockAt: number | null;
  /** Box contents, assembly lines or labour duration. */
  details: string[];
  /** Tag names, by name. */
  tags: string[];
  /** Archived (SS-264): hidden unless "Show archived" is on. */
  archived: boolean;
};

export const rowKey = (type: InventoryType, id: number) => `${type}-${id}`;

export function toRow(
  type: InventoryType,
  record: InventoryRecord,
  details: string[] = [],
  tags: string[] = [],
): InventoryRow {
  return {
    key: rowKey(type, record.id),
    type,
    id: record.id,
    sku: record.sku,
    name: record.name,
    price: record.price,
    cost: record.cost,
    quantity: type === "labour" ? null : (record.quantity ?? 0),
    lowStockAt: type === "labour" ? null : (record.lowStockAt ?? null),
    details,
    tags,
    archived: record.archived ?? false,
  };
}

/** "4 × Ceramic Brake Pad Set". */
export function boxDetails(
  box: { containedItemId: number | null; containedQuantity: number | null },
  itemNames: Map<number, string>,
): string | null {
  if (box.containedItemId === null) return null;
  const name = itemNames.get(box.containedItemId) ?? "Unknown item";
  return `${box.containedQuantity ?? 0} × ${name}`;
}

export const labourDetails = (duration: number | null) =>
  duration === null ? null : formatDuration(duration);

/** One "4 × Ceramic Brake Pad Set" per assembly line. */
export const assemblyDetails = (
  lines: { item: { name: string }; quantity: number }[],
) => lines.map((line) => `${line.quantity} × ${line.item.name}`);

/** By name, then type tab order, then id. */
export function sortRows(rows: InventoryRow[]): InventoryRow[] {
  return [...rows].sort(
    (a, b) =>
      a.name.localeCompare(b.name) ||
      INVENTORY_TYPES.indexOf(a.type) - INVENTORY_TYPES.indexOf(b.type) ||
      a.id - b.id,
  );
}

// ----- Low stock -----

export type StockStatus = "low" | "below-zero";

export const STOCK_TONE: Record<StockStatus, "awaiting" | "critical"> = {
  low: "awaiting",
  "below-zero": "critical",
};

/** Below zero wins over low. A row without a threshold is never low. */
export function stockStatus(row: InventoryRow): StockStatus | null {
  if (row.quantity === null) return null;
  if (row.quantity < 0) return "below-zero";
  if (row.lowStockAt !== null && row.quantity <= row.lowStockAt) return "low";
  return null;
}

// ----- Search, filter and counts -----

export type TypeTab = "all" | InventoryType;

/** Tabs of list Filter bar, in order. */
export const TYPE_TABS: TypeTab[] = ["all", ...INVENTORY_TYPES];

/** Fuzzy match on name, SKU and tag names, as every list toolbar. */
export const matchesSearch = (row: InventoryRow, query: string) =>
  fuzzyMatch(query, [row.name, row.sku, ...row.tags]);

/** True when row has any of `picked` tags; no picked tag shows every row. */
export function hasAnyTag(row: InventoryRow, picked: string[]): boolean {
  if (picked.length === 0) return true;
  const keys = new Set(picked.map(tagKey));
  return row.tags.some((name) => keys.has(tagKey(name)));
}

/**
 * Rows that match search, "Low stock only", Tags filter and "Show archived",
 * before tab filter.
 */
export function matchingRows(
  rows: InventoryRow[],
  query: string,
  lowStockOnly: boolean,
  pickedTags: string[] = [],
  showArchived = false,
): InventoryRow[] {
  return rows.filter(
    (row) =>
      (showArchived || !row.archived) &&
      matchesSearch(row, query) &&
      (!lowStockOnly || stockStatus(row) !== null) &&
      hasAnyTag(row, pickedTags),
  );
}

/** Row count per tab; give it search matches, so tabs count matches. */
export const countByTab = (rows: InventoryRow[]) =>
  tabCounts<InventoryRow, TypeTab>(rows, TYPE_TABS, "all", (row) => row.type);

export const rowsOfTab = (rows: InventoryRow[], tab: TypeTab) =>
  tab === "all" ? rows : rows.filter((row) => row.type === tab);

// ----- Tags (SS-262) -----

/** Case and end spaces of a tag name do not count, as in `set_tags`. */
export const tagKey = (name: string) => name.trim().toLowerCase();

/** Trimmed names without blank ones; a repeat keeps its first spelling. */
export function cleanTags(names: string[]): string[] {
  const seen = new Set<string>();
  const clean: string[] = [];
  for (const name of names) {
    const key = tagKey(name);
    if (key === "" || seen.has(key)) continue;
    seen.add(key);
    clean.push(name.trim());
  }
  return clean;
}

/**
 * Tag that typed text adds when a tag field loses focus: spelling of a known
 * tag with same name, else trimmed text (as its "Add" entry). Null for blank
 * or picked names.
 */
export function typedTag(
  typed: string,
  options: string[],
  picked: string[],
): string | null {
  const key = tagKey(typed);
  if (key === "" || picked.some((name) => tagKey(name) === key)) return null;
  return cleanTags(options).find((name) => tagKey(name) === key) ??
    typed.trim();
}

/** Tags of a form, as text that does not change with order or case. */
export const tagsSnapshot = (names: string[]) =>
  cleanTags(names).map(tagKey).sort().join("\n");

/**
 * Tag names of each row key (`rowKey`), by name as `read_tags` gives. Old
 * tags with one name in 2 cases give that name once.
 */
export function tagsByRow(tags: TagWithLinks[]): Map<string, string[]> {
  const byRow = new Map<string, string[]>();
  const add = (type: InventoryType, ids: number[], name: string) => {
    for (const id of ids) {
      const key = rowKey(type, id);
      const names = byRow.get(key) ?? [];
      if (!names.some((other) => tagKey(other) === tagKey(name))) {
        byRow.set(key, [...names, name]);
      }
    }
  };
  for (const tag of tags) {
    add("item", tag.items, tag.name);
    add("box", tag.itemBoxes, tag.name);
    add("labour", tag.labour, tag.name);
    add("assembly", tag.assemblies, tag.name);
  }
  return byRow;
}

/** Owner of `set_tags`. */
export function tagOwner(type: InventoryType, id: number): TagOwner {
  switch (type) {
    case "item":
      return { item: id };
    case "box":
      return { itemBox: id };
    case "labour":
      return { labour: id };
    case "assembly":
      return { assembly: id };
  }
}

/** Pills of a list row: at most 2 names, then "+N" for the others. */
export const TAG_PILLS = 2;

// ----- Form rules -----

export type FormField =
  | "name"
  | "sku"
  | "price"
  | "cost"
  | "quantity"
  | "lowStockAt"
  | "containedItemId"
  | "containedQuantity"
  | "duration";

/**
 * Values of a create or edit form. Number inputs give null while empty.
 * On assembly form, `price` is "Manual price"; `quantity` is "Starting
 * quantity" (create) or "In stock" (edit).
 */
export type InventoryForm = {
  name: string;
  sku: string;
  price: number | null;
  cost: number | null;
  quantity: number | null;
  lowStockAt: number | null;
  containedItemId: number | null;
  containedQuantity: number | null;
  duration: number | null;
};

export const emptyForm = (): InventoryForm => ({
  name: "",
  sku: "",
  price: null,
  cost: null,
  quantity: null,
  lowStockAt: null,
  containedItemId: null,
  containedQuantity: null,
  duration: null,
});

/** Validated fields of each type. Discount and tax class are optional Selects. */
export const FORM_FIELDS: Record<
  InventoryType,
  { required: FormField[]; optional: FormField[] }
> = {
  item: {
    required: ["name", "sku"],
    optional: ["price", "cost", "quantity", "lowStockAt"],
  },
  box: {
    required: ["name", "sku", "containedItemId", "containedQuantity"],
    optional: ["price", "cost", "quantity", "lowStockAt"],
  },
  labour: {
    required: ["name", "sku", "duration"],
    optional: ["price", "cost"],
  },
  assembly: {
    required: ["name", "sku"],
    optional: ["price", "quantity", "lowStockAt"],
  },
};

export type FieldErrors = Partial<Record<FormField, string>>;

const isEmpty = (value: number | null | undefined) =>
  value === null || value === undefined || Number.isNaN(value);
const isWhole = (value: number, min: number) =>
  Number.isInteger(value) && value >= min;
/** 0 or more with at most 2 decimals, same rule as manual price of services. */
export const isMoney = (value: number) =>
  /^\d+(\.\d{1,2})?$/.test(String(value));

export type NumberField =
  | "price"
  | "cost"
  | "quantity"
  | "lowStockAt"
  | "containedQuantity"
  | "duration";

/**
 * Error of each number field. A number input whose text is not a number
 * (such as "12,50") gives it too, since its value reads as empty.
 */
export const NUMBER_ERROR: Record<NumberField, string> = {
  price: "Enter a price such as 89.99, or leave the field empty.",
  cost: "Enter a cost such as 55.00, or leave the field empty.",
  quantity: "Enter a whole number, or leave the field empty.",
  lowStockAt: "Enter a whole number, 0 or more, or leave the field empty.",
  containedQuantity: "Enter 1 or more.",
  duration: "Enter a duration of 1 minute or more.",
};

// An empty optional field is never an error; a typed value must be valid.
function fieldError(field: FormField, form: InventoryForm): string | null {
  switch (field) {
    case "name":
      return form.name.trim() === "" ? "Enter a name." : null;
    case "sku":
      return form.sku.trim() === "" ? "Enter a SKU." : null;
    case "price":
      return isEmpty(form.price) || isMoney(form.price!)
        ? null
        : NUMBER_ERROR.price;
    case "cost":
      return isEmpty(form.cost) || isMoney(form.cost!)
        ? null
        : NUMBER_ERROR.cost;
    case "quantity":
      return isEmpty(form.quantity) || Number.isInteger(form.quantity)
        ? null
        : NUMBER_ERROR.quantity;
    case "lowStockAt":
      return isEmpty(form.lowStockAt) || isWhole(form.lowStockAt!, 0)
        ? null
        : NUMBER_ERROR.lowStockAt;
    case "containedItemId":
      return form.containedItemId === null ? "Choose an item." : null;
    case "containedQuantity":
      return !isEmpty(form.containedQuantity) &&
        isWhole(form.containedQuantity!, 1)
        ? null
        : NUMBER_ERROR.containedQuantity;
    case "duration":
      return !isEmpty(form.duration) && isWhole(form.duration!, 1)
        ? null
        : NUMBER_ERROR.duration;
  }
}

export function validateForm(
  type: InventoryType,
  form: InventoryForm,
): FieldErrors {
  const errors: FieldErrors = {};
  const { required, optional } = FORM_FIELDS[type];
  for (const field of [...required, ...optional]) {
    const error = fieldError(field, form);
    if (error !== null) errors[field] = error;
  }
  return errors;
}

export const isFormValid = (type: InventoryType, form: InventoryForm) =>
  Object.keys(validateForm(type, form)).length === 0;

/**
 * Largest quantity of one assembly Contents line. Same as `MAX_QUANTITY` in
 * `complete_assembly.rs`, which refuses a larger line at save.
 */
export const MAX_LINE_QUANTITY = 1000000;

/** Quantity of one assembly Contents line. */
export function lineQuantityError(quantity: number | null): string | null {
  if (isEmpty(quantity) || !isWhole(quantity!, 1)) return "Enter 1 or more.";
  if (quantity! > MAX_LINE_QUANTITY) {
    return `Enter ${MAX_LINE_QUANTITY} or less.`;
  }
  return null;
}
