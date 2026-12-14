<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PurchaseOrderViews from "$lib/components/PurchaseOrderViews.svelte";
  import { fuzzyFilter } from "$lib/fuzzy";
  import { tabCounts } from "$lib/helper/listCounts";
  import { poList } from "$lib/state/purchaseOrderList.svelte";
  import { rowClick, rowKey } from "$lib/rowLink";
  import {
    loadPoStatuses,
    statusName,
    statusVariantOf,
  } from "$lib/purchaseOrderStatus";
  import { reorderCount } from "$lib/reorderList";
  import type { CompletePurchaseOrder } from "$lib/types/CompletePurchaseOrder";
  import type { ReorderRow } from "$lib/types/ReorderRow";
  import type { Vendor } from "$lib/types/Vendor";

  let vendors = $state<Vendor[]>([]);
  const purchaseOrders = $derived(poList.purchaseOrders);
  let loading = $state(true);
  let error = $state<string | null>(null);

  onMount(async () => {
    // Count of "To reorder" view; without it, view switch shows no count.
    invoke<ReorderRow[]>("read_reorder_list")
      .then((rows) => (poList.reorderCount = reorderCount(rows)))
      .catch(() => (poList.reorderCount = null));
    try {
      [vendors, poList.purchaseOrders, poList.statuses] = await Promise.all([
        invoke<Vendor[]>("read_vendor"),
        invoke<CompletePurchaseOrder[]>("read_complete_purchase_order"),
        loadPoStatuses(),
      ]);
      poList.orderCount = poList.purchaseOrders.length;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  });

  // One filter button per status in the po_status table, after "All".
  const filters = $derived<{ value: "All" | number; label: string }[]>([
    { value: "All", label: "All" },
    ...poList.statuses.map((s) => ({ value: Number(s.id), label: s.name })),
  ]);

  const vendorName = (id: number | null) =>
    vendors.find((v) => v.id == id)?.name ?? "—";

  // Names of everything on the order: items first, then item boxes.
  const lineNames = (po: CompletePurchaseOrder) => [
    ...po.items.map((l) => l.item.name),
    ...po.itemBoxes.map((l) => l.itemBox.name),
  ];

  const statusOf = (complete: CompletePurchaseOrder) =>
    Number(complete.purchaseOrder.statusId);

  const matches = $derived(
    fuzzyFilter(purchaseOrders, poList.search, (complete) => [
      complete.purchaseOrder.orderId,
      complete.purchaseOrder.name,
      vendorName(complete.purchaseOrder.vendorId),
      ...lineNames(complete),
    ]),
  );

  // Tab counts show search matches (design-components 3.1).
  const counts = $derived(
    tabCounts(
      matches,
      filters.map((f) => f.value),
      "All",
      statusOf,
    ),
  );

  const visible = $derived(
    poList.activeFilter === "All"
      ? matches
      : matches.filter((complete) => statusOf(complete) === poList.activeFilter),
  );
</script>

<div class="page-toolbar">
  <PurchaseOrderViews active="orders" />

  <div class="search-input-wrapper">
    <span class="table-search-icon"><Icon name="search" size="sm" /></span>
    <input
      class="table-search-input"
      type="search"
      placeholder="Search orders, vendors…"
      bind:value={poList.search}
    />
  </div>

  <div class="status-filter-bar status-filter-bar-compact">
    {#each filters as f (f.value)}
      {@const active = poList.activeFilter === f.value}
      <button
        type="button"
        class="filter-btn"
        class:active
        onclick={() => (poList.activeFilter = f.value)}
      >
        {f.label}
        <span class={["count-chip", { "count-chip-accent": active }]}
          >{counts.get(f.value) ?? 0}</span
        >
      </button>
    {/each}
  </div>

  <button
    type="button"
    class="btn btn-primary"
    onclick={() => goto(`/purchase-orders/temp-${crypto.randomUUID()}`)}
  >
    New purchase order
  </button>
</div>

<div class="po-results data-table-container">
  <div class="table-scroll-wrap">
    <table class="data-table">
      <thead>
        <tr>
          <th class="col-sku">Order #</th>
          <th>Name</th>
          <th class="col-md">Vendor</th>
          <th>Contents</th>
          <th class="col-md">Ordered</th>
          <th class="col-md">Arrival</th>
          <th class="col-md">Status</th>
        </tr>
      </thead>

      <tbody>
        {#each visible as complete (complete.purchaseOrder.id)}
          {@const po = complete.purchaseOrder}
          {@const names = lineNames(complete)}
          {@const status = statusName(poList.statuses, po.statusId)}
          {@const variant = statusVariantOf(status)}
          {@const href = `/purchase-orders/${po.id}`}
          <tr
            class={["row-clickable", variant && `row-status-${variant}`]}
            tabindex="0"
            onclick={(e) => rowClick(e, href)}
            onkeydown={(e) => rowKey(e, href)}
          >
            <td>
              <a class="order-link" {href}>{po.orderId}</a>
            </td>
            <td><span class="cell-primary-text">{po.name}</span></td>
            <td>{vendorName(po.vendorId)}</td>
            <td title={names.join("\n")}>
              {#if names.length === 0}
                <span class="cell-sub-text">—</span>
              {:else}
                {names[0]}
                {#if names.length > 1}
                  <span class="cell-sub-text">+{names.length - 1} more</span>
                {/if}
              {/if}
            </td>
            <td>{po.orderDate}</td>
            <td>
              {#if po.arrivalDate}
                {po.arrivalDate}
              {:else}
                <span class="cell-sub-text">—</span>
              {/if}
            </td>
            <td>
              {#if status}
                <span
                  class="status-pill {variant ? `status-pill-${variant}` : ''}"
                >
                  {status}
                </span>
              {:else}
                <span class="cell-sub-text">—</span>
              {/if}
            </td>
          </tr>
        {:else}
          <tr>
            <td colspan="7" class="list-message">
              {#if error}
                <Banner tone="error">{error}</Banner>
              {:else}
                <p class="empty-state">
                  {loading ? "Loading…" : "No purchase orders found."}
                </p>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  /* List page: full width under toolbar, page padding and gutter */
  .po-results {
    margin: var(--layout-page-padding) var(--layout-page-gutter);
    box-sizing: border-box;
  }

  /* Token widths (decision 5); Name and Contents share free width */
  .col-sku {
    width: var(--table-col-sku-width);
  }
  .col-md {
    width: var(--table-col-md-width);
  }

  /* Banner and empty text wrap; padding keeps Banner off row edges */
  .po-results .list-message {
    padding: var(--space-12);
    white-space: normal;
  }
</style>
