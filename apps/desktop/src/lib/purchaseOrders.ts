import { invoke } from "@tauri-apps/api/core";
import type { PurchaseOrder } from "./types/PurchaseOrder";

// Next "PO-<year>-NNN" after highest existing one of that year. Other years
// and order ids without a number do not count.
export function nextOrderIdFrom(
  existing: Pick<PurchaseOrder, "orderId">[],
  year: number,
): string {
  const prefix = `PO-${year}-`;
  const max = existing.reduce((m, o) => {
    if (!o.orderId.startsWith(prefix)) return m;
    const n = parseInt(o.orderId.slice(prefix.length), 10);
    return Number.isNaN(n) ? m : Math.max(m, n);
  }, 0);
  return `${prefix}${String(max + 1).padStart(3, "0")}`;
}

// Next order id of current year, from all purchase orders.
export async function nextOrderId(): Promise<string> {
  const existing = await invoke<PurchaseOrder[]>("read_purchase_order");
  return nextOrderIdFrom(existing, new Date().getFullYear());
}
