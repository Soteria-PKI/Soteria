import { invoke } from "@tauri-apps/api/core";
import type { SoStatus } from "$lib/types/SoStatus";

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
