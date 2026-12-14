// Logic of "To reorder" view (SS-260): vendor groups, input of "Create PO",
// and banner text of service order list.
import type { CompletePurchaseOrderInput } from "./types/CompletePurchaseOrderInput";
import type { JuncAssemblyItem } from "./types/JuncAssemblyItem";
import type { PurchaseOrderLineInput } from "./types/PurchaseOrderLineInput";
import type { ReorderKind } from "./types/ReorderKind";
import type { ReorderReason } from "./types/ReorderReason";
import type { ReorderRow } from "./types/ReorderRow";
import type { Vendor } from "./types/Vendor";

// po_status row that schema creates; "Create PO" makes Pending orders.
export const PENDING_STATUS_ID = 1;

const REASON_TEXT: Record<ReorderReason, string> = {
  neededForOrders: "Needed for SO's",
  lowStock: "Low stock",
};

export const reasonText = (reason: ReorderReason) => REASON_TEXT[reason];

// Ids repeat across item and item_box, so a row key has its kind.
export const rowKey = (row: { kind: ReorderKind; id: number }) =>
  `${row.kind}:${row.id}`;

// Page state of one row, not saved.
export type RowState = { checked: boolean; quantity: number | null };

// Rows are checked when view opens, with suggested quantity. A covered row
// (SS-263) has nothing left to order, so it starts unchecked.
export const initialRowState = (row: ReorderRow): RowState => ({
  checked: !row.covered,
  quantity: row.suggestedQuantity,
});

// Covered rows show only with "Show covered" on.
export const visibleRows = (rows: ReorderRow[], showCovered: boolean) =>
  showCovered ? rows : rows.filter((r) => !r.covered);

// Count of "To reorder" view: rows with something left to order.
export const reorderCount = (rows: ReorderRow[]) =>
  rows.filter((r) => !r.covered).length;

export const stateOf = (row: ReorderRow, states: Map<string, RowState>) =>
  states.get(rowKey(row)) ?? initialRowState(row);

// An emptied number input gives undefined, so == null covers both.
export const quantityValid = (q: number | null | undefined) =>
  q != null && Number.isInteger(q) && q >= 1;

// Vendor of a row: its override (by row key) when row has a link to that
// vendor, else its preferred vendor. null = "No vendor".
export function selectedVendorId(
  row: ReorderRow,
  overrides: Map<string, number>,
): number | null {
  const override = overrides.get(rowKey(row));
  if (row.vendors.some((v) => v.vendorId === override)) return override!;
  return row.preferredVendorId ?? row.vendors[0]?.vendorId ?? null;
}

export type VendorGroup = {
  vendorId: number | null;
  vendorName: string;
  rows: ReorderRow[];
};

export const NO_VENDOR = "No vendor";

// Groups by selected vendor, by vendor name, "No vendor" last. Rows keep
// their order in each group.
export function groupByVendor(
  rows: ReorderRow[],
  overrides: Map<string, number>,
): VendorGroup[] {
  const groups = new Map<number | null, VendorGroup>();
  for (const row of rows) {
    const vendorId = selectedVendorId(row, overrides);
    let group = groups.get(vendorId);
    if (!group) {
      const vendorName =
        row.vendors.find((v) => v.vendorId === vendorId)?.name ?? NO_VENDOR;
      group = { vendorId, vendorName, rows: [] };
      groups.set(vendorId, group);
    }
    group.rows.push(row);
  }
  return [...groups.values()].sort((a, b) => {
    if (a.vendorId === null) return 1;
    if (b.vendorId === null) return -1;
    return a.vendorName.localeCompare(b.vendorName) || a.vendorId - b.vendorId;
  });
}

// "Create PO" is possible with 1 or more checked rows, each with a
// quantity of 1 or more.
export function canCreatePurchaseOrder(
  rows: ReorderRow[],
  states: Map<string, RowState>,
): boolean {
  const checked = rows.map((r) => stateOf(r, states)).filter((s) => s.checked);
  return checked.length > 0 && checked.every((s) => quantityValid(s.quantity));
}

// Input of create_complete_purchase_order for checked rows of a group:
// Pending, ordered `today` (YYYY-MM-DD), named "Reorder <vendor>". Line cost
// is cost of row's link to `vendor`, or empty without a link (a vendor from
// "No vendor" dialog). Throws on a checked row with a bad quantity.
export function reorderPurchaseOrder(
  vendor: Pick<Vendor, "id" | "name">,
  rows: ReorderRow[],
  states: Map<string, RowState>,
  orderId: string,
  today: string,
): CompletePurchaseOrderInput {
  const lines = (kind: ReorderKind): PurchaseOrderLineInput[] =>
    rows
      .filter((row) => row.kind === kind && stateOf(row, states).checked)
      .map((row) => {
        const quantity = stateOf(row, states).quantity;
        if (!quantityValid(quantity))
          throw new Error(`Quantity of ${row.name} must be 1 or more`);
        const link = row.vendors.find((v) => v.vendorId === vendor.id);
        return { id: row.id, quantity: quantity!, cost: link?.cost ?? null };
      });
  return {
    purchaseOrder: {
      id: 0,
      orderId,
      name: `Reorder ${vendor.name}`,
      vendorId: vendor.id,
      orderDate: today,
      arrivalDate: null,
      statusId: PENDING_STATUS_ID,
    },
    items: lines("item"),
    itemBoxes: lines("itemBox"),
  };
}

// Banner text of service order list.
export const belowZeroText = (count: number) =>
  count === 1
    ? "1 item has stock below zero."
    : `${count} items have stock below zero.`;

// Keys of "Needed for SO's" rows. Banner counts them, and a service order
// line shows "Reorder" for them, so both follow reorder list.
export const neededForOrdersKeys = (rows: ReorderRow[]) =>
  new Set(
    rows.filter((r) => r.reason === "neededForOrders").map((r) => rowKey(r)),
  );

// Part item ids of each kit, from junc_assembly_item rows.
export function kitPartsOf(links: JuncAssemblyItem[]): Map<number, number[]> {
  const parts = new Map<number, number[]>();
  for (const { assemblyId, itemId } of links) {
    if (assemblyId === null || itemId === null) continue;
    parts.set(assemblyId, [...(parts.get(assemblyId) ?? []), itemId]);
  }
  return parts;
}

// "Reorder" on a service order line: its item is a "Needed for SO's" row,
// or for a kit, one of its parts is. A kit has no row of its own.
export function lineNeedsReorder(
  line: { kind: "item" | "labour" | "assembly"; id: number },
  needed: Set<string>,
  kitParts: Map<number, number[]>,
): boolean {
  const itemNeeded = (id: number) => needed.has(rowKey({ kind: "item", id }));
  if (line.kind === "item") return itemNeeded(line.id);
  if (line.kind === "assembly")
    return (kitParts.get(line.id) ?? []).some(itemNeeded);
  return false;
}
