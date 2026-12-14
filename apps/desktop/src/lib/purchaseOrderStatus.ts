import { invoke } from "@tauri-apps/api/core";
import type { PoStatus } from "$lib/types/PoStatus";

// The valid statuses come from the po_status table. They don't change while
// the app runs, so they are read once and shared.
let statuses: Promise<PoStatus[]> | null = null;

export function loadPoStatuses(): Promise<PoStatus[]> {
  statuses ??= invoke<PoStatus[]>("read_po_status").catch((e) => {
    statuses = null; // try again on the next call
    throw e;
  });
  return statuses;
}

export const statusName = (
  list: PoStatus[],
  id: number | null | undefined,
) => (id == null ? undefined : list.find((s) => s.id == id)?.name);

// Map PO status name -> shared status classes from lib/styles. This is a
// display concern, so it stays in the frontend.
const statusVariant: Record<string, string> = {
  Pending: "awaiting",
  "In Transit": "progress",
  Finished: "completed",
};

export const statusVariantOf = (status: string | null | undefined) =>
  status ? statusVariant[status] : undefined;

// Only Pending orders have editable fields and lines. A Pending or In Transit
// order can change its status; only a receipt sets Finished, and a Finished
// order can no longer change (SS-259).
export const EDITABLE_STATUS = "Pending";
export const IN_TRANSIT_STATUS = "In Transit";
export const FINISHED_STATUS = "Finished";
