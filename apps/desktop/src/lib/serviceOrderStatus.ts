import { invoke } from "@tauri-apps/api/core";
import type { SoStatus } from "./types/SoStatus";

// Ids of the rows in the so_status table. The backend relies on the same ids:
// "En cours" and "Fini" orders have their stock taken, and "Fini" is locked.
// "Archivé" orders hold no stock and are hidden from list.
export const STATUS_WAITING = 1;
export const STATUS_IN_PROGRESS = 2;
export const STATUS_FINISHED = 3;
export const STATUS_ARCHIVED = 4;

// Order the arrows step through.
const ORDER = [STATUS_WAITING, STATUS_IN_PROGRESS, STATUS_FINISHED];

// The statuses don't change while the app runs, so they are read once.
let statuses: Promise<SoStatus[]> | null = null;

export function loadSoStatuses(): Promise<SoStatus[]> {
  statuses ??= invoke<SoStatus[]>("read_so_status").catch((e) => {
    statuses = null; // try again on the next call
    throw e;
  });
  return statuses;
}

export const statusName = (list: SoStatus[], id: number | null | undefined) =>
  id == null ? undefined : list.find((s) => s.id === id)?.name;

// Status id -> shared status classes from lib/styles (status-pill-*, row-status-*).
const variants: Record<number, string> = {
  [STATUS_WAITING]: "awaiting",
  [STATUS_IN_PROGRESS]: "progress",
  [STATUS_FINISHED]: "completed",
  [STATUS_ARCHIVED]: "archived",
};
export const statusVariantOf = (id: number | null | undefined) =>
  id == null ? undefined : variants[id];

// Position of a status in that order, for sorting. Unknown statuses go last.
export const statusRank = (id: number) => {
  const index = ORDER.indexOf(id);
  return index === -1 ? ORDER.length : index;
};

// The next / previous status for the list arrows, or undefined at either end.
// A finished order can't go back.
export const nextStatus = (id: number) => ORDER[ORDER.indexOf(id) + 1];
export const previousStatus = (id: number) =>
  id === STATUS_FINISHED ? undefined : ORDER[ORDER.indexOf(id) - 1];

// Statuses whose orders hold stock: `holds_stock` in complete_service_order.rs.
export const takesStock = (id: number) =>
  id === STATUS_IN_PROGRESS || id === STATUS_FINISHED;

/** Target of an order line and its quantity (null: input is empty). */
export type StockLine = { kind: string; id: number; quantity: number | null };

/**
 * Stock that a save takes for target `kind` `id` (SS-258): sum of `draft`
 * lines of that target minus what `saved` lines hold of it. Pass `saved` as
 * [] when saved order holds no stock. A removed held line is not in `draft`,
 * so it counts 0. Below 1: save takes nothing more.
 */
export function neededStock(
  draft: StockLine[],
  saved: StockLine[],
  kind: string,
  id: number,
): number {
  const sum = (lines: StockLine[]) =>
    lines
      .filter((l) => l.kind === kind && l.id === id)
      .reduce((total, l) => total + (l.quantity ?? 0), 0);
  return sum(draft) - sum(saved);
}
