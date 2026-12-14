<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { fuzzyFilter } from "$lib/fuzzy";
  import { tabCounts } from "$lib/helper/listCounts";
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

  // Arrival state -> shared status classes from lib/styles.
  const stateVariant: Record<ArrivalState, string> = {
    "in-transit": "progress",
    pending: "awaiting",
    overdue: "critical",
  };

  const matches = $derived(
    fuzzyFilter(incomingItems, search, (incoming) => [
      incoming.productName,
      incoming.sku,
      incoming.vendorName,
      incoming.orderNumber,
    ]),
  );

  // Tab counts show search matches (design-components 3.1).
  const counts = $derived(
    tabCounts<IncomingItem, ArrivalState | "all">(
      matches,
      filters.map((f) => f.value),
      "all",
      (incoming) => incoming.state,
    ),
  );

  const visible = $derived(
    activeFilter === "all"
      ? matches
      : matches.filter((incoming) => incoming.state === activeFilter),
  );
</script>

<section class="incoming-screen">
  <div class="page-toolbar">
    <div class="search-input-wrapper">
      <span class="table-search-icon"><Icon name="search" size="sm" /></span>
      <input
        class="table-search-input"
        type="search"
        placeholder="Search items, vendors, orders…"
        bind:value={search}
      />
    </div>

    <div class="status-filter-bar status-filter-bar-compact">
      {#each filters as f (f.value)}
        {@const active = activeFilter === f.value}
        <button
          type="button"
          class="filter-btn"
          class:active
          onclick={() => (activeFilter = f.value)}
        >
          {f.label}
          <span class={["count-chip", { "count-chip-accent": active }]}
            >{counts.get(f.value) ?? 0}</span
          >
        </button>
      {/each}
    </div>
  </div>

  <div class="incoming-results data-table-container">
    <div class="table-scroll-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th>Item</th>
            <th class="col-md">Order #</th>
            <th class="col-md">Vendor</th>
            <th class="col-md">Arrival</th>
            <th class="col-narrow cell-money">Qty</th>
            <th class="col-narrow cell-money">In stock</th>
            <th class="col-md">Status</th>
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
              <td class="cell-money">{incoming.quantityOrdered ?? "—"}</td>
              <td class="cell-money">{incoming.currentStock ?? "—"}</td>
              <td>
                <span class="status-pill status-pill-{variant}">
                  {incoming.state === "overdue" ? "Overdue" : incoming.status}
                </span>
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="7" class="list-message">
                {#if error}
                  <Banner tone="error">{error}</Banner>
                {:else}
                  <p class="empty-state">
                    {loading ? "Loading…" : "No incoming items."}
                  </p>
                {/if}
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
    background: var(--bg-page);
  }

  /* List page: full width under toolbar, page padding and gutter */
  .incoming-results {
    margin: var(--layout-page-padding) var(--layout-page-gutter);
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

  /* Token widths (decision 5); Item takes free width */
  .col-md {
    width: var(--table-col-md-width);
  }
  .col-narrow {
    width: var(--table-col-narrow-width);
  }

  /* Name and details on two lines in the same cell */
  .incoming-results :global(.cell-primary-text),
  .incoming-results :global(.cell-sub-text) {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Banner and empty text wrap; padding keeps Banner off row edges */
  .incoming-results .list-message {
    padding: var(--space-12);
    white-space: normal;
  }
</style>
