<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import {
    arrivalText,
    findIncomingItems,
    linesFromCompleteOrders,
    linesFromSimpleOrders,
    today,
    type ArrivalState,
    type CompleteOrderData,
    type IncomingItem,
    type OrderLine,
    type ProductData,
    type SimpleOrderData,
    type StatusData,
    type VendorData,
  } from "$lib/incomingItems";

  let incomingItems = $state<IncomingItem[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let search = $state("");
  let activeFilter = $state<ArrivalState | "all">("all");

  // Reads the purchase orders with their lines (SS-212). If the app doesn't
  // have that command yet, reads the simple purchase orders of main instead.
  async function readOrderLines(): Promise<OrderLine[]> {
    try {
      const [orders, statuses] = await Promise.all([
        invoke<CompleteOrderData[]>("read_complete_purchase_order"),
        invoke<StatusData[]>("read_po_status"),
      ]);
      return linesFromCompleteOrders(orders, statuses);
    } catch (e) {
      // Tauri answers "Command <name> not found" for a missing command.
      if (!/Command \S+ not found/.test(String(e))) throw e;
    }

    const [orders, items, itemBoxes] = await Promise.all([
      invoke<SimpleOrderData[]>("read_purchase_order"),
      invoke<ProductData[]>("read_item"),
      invoke<ProductData[]>("read_item_box"),
    ]);
    return linesFromSimpleOrders(orders, items, itemBoxes);
  }

  onMount(async () => {
    try {
      const [lines, vendors] = await Promise.all([
        readOrderLines(),
        invoke<VendorData[]>("read_vendor"),
      ]);
      incomingItems = findIncomingItems(lines, vendors, today());
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  });

  const filters: { label: string; value: ArrivalState | "all" }[] = [
    { label: "All", value: "all" },
    { label: "In transit", value: "in-transit" },
    { label: "Pending", value: "pending" },
    { label: "Overdue", value: "overdue" },
  ];

  const countFor = (value: ArrivalState | "all") =>
    value === "all"
      ? incomingItems.length
      : incomingItems.filter((incoming) => incoming.state === value).length;

  // Arrival state -> shared status classes from lib/styles.
  const stateVariant: Record<ArrivalState, string> = {
    "in-transit": "progress",
    pending: "awaiting",
    overdue: "critical",
  };

  const visible = $derived(
    incomingItems.filter((incoming) => {
      if (activeFilter !== "all" && incoming.state !== activeFilter)
        return false;
      const q = search.trim().toLowerCase();
      return (
        !q ||
        incoming.productName.toLowerCase().includes(q) ||
        (incoming.sku?.toLowerCase().includes(q) ?? false) ||
        (incoming.vendorName?.toLowerCase().includes(q) ?? false) ||
        incoming.orderNumber.toLowerCase().includes(q)
      );
    }),
  );
</script>

<section class="incoming-screen">
  <div class="table-toolbar incoming-toolbar">
    <div class="search-input-wrapper">
      <input
        class="table-search-input"
        type="search"
        placeholder="Search items, vendors, orders…"
        bind:value={search}
      />
    </div>

    <div class="status-filter-bar">
      {#each filters as f (f.value)}
        <button
          type="button"
          class="filter-btn"
          class:active={activeFilter === f.value}
          onclick={() => (activeFilter = f.value)}
        >
          {f.label}
          <span class="filter-count">{countFor(f.value)}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="incoming-results data-table-container">
    <div class="table-scroll-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-item">Item</th>
            <th class="col-order">Order #</th>
            <th class="col-vendor">Vendor</th>
            <th class="col-arrival">Arrival</th>
            <th class="col-qty numeric">Qty</th>
            <th class="col-stock numeric">In stock</th>
            <th class="col-status">Status</th>
          </tr>
        </thead>

        <tbody>
          {#each visible as incoming (incoming.key)}
            {@const variant = stateVariant[incoming.state]}
            <tr class="row-status-{variant}">
              <td>
                <span class="cell-primary-text">{incoming.productName}</span>
                <span class="cell-sub-text">
                  {[incoming.productType, incoming.sku]
                    .filter(Boolean)
                    .join(" · ") || "—"}
                </span>
              </td>
              <td>
                <span class="cell-primary-text">{incoming.orderNumber}</span>
                <span class="cell-sub-text">Ordered {incoming.orderDate}</span>
              </td>
              <td>{incoming.vendorName ?? "—"}</td>
              <td>
                <span class="cell-primary-text">
                  {incoming.arrivalDate ?? "—"}
                </span>
                <span class="cell-sub-text">
                  {arrivalText(incoming.daysUntilArrival)}
                </span>
              </td>
              <td class="numeric">{incoming.quantityOrdered ?? "—"}</td>
              <td class="numeric">{incoming.currentStock ?? "—"}</td>
              <td>
                <span class="status-pill status-pill-{variant}">
                  {incoming.state === "overdue" ? "Overdue" : incoming.status}
                </span>
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="7" class="cell-sub-text">
                {loading ? "Loading…" : (error ?? "No incoming items.")}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</section>

<style>
  /* Same screen layout as the purchase orders list */
  .incoming-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    background: var(--surface-subtle, #f1f5f9);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }

  /* Toolbar stays pinned to the top of the screen */
  .incoming-toolbar {
    position: sticky;
    top: 0;
    z-index: 20;
    box-sizing: border-box;
    max-width: 100%;
    flex-wrap: wrap;
  }
  .incoming-toolbar :global(.search-input-wrapper) {
    flex: 1 1 160px;
    min-width: 0;
  }
  .incoming-toolbar :global(.status-filter-bar) {
    flex: 2 1 240px;
    min-width: 0;
  }
  .incoming-toolbar :global(.filter-btn) {
    min-width: 0;
    padding: 0 6px;
  }

  /* Results list centered horizontally, inside the horizontal space */
  .incoming-results {
    width: calc(100% - 32px);
    max-width: 1100px;
    margin: 24px auto;
    box-sizing: border-box;
  }
  .incoming-results :global(.table-scroll-wrap) {
    overflow-x: hidden;
  }
  .incoming-results :global(.data-table) {
    table-layout: fixed;
  }
  .incoming-results :global(.data-table th),
  .incoming-results :global(.data-table td) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .col-item {
    width: 24%;
  }
  .col-order,
  .col-vendor {
    width: 16%;
  }
  .col-arrival {
    width: 15%;
  }
  .col-qty,
  .col-stock {
    width: 8%;
  }
  .col-status {
    width: 13%;
  }

  /* Name and details on two lines in the same cell */
  .incoming-results :global(.cell-primary-text),
  .incoming-results :global(.cell-sub-text) {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .numeric {
    text-align: right;
  }
</style>
