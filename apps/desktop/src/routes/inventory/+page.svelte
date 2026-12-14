<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import {
    assemblyDetails,
    boxDetails,
    countByTab,
    editPath,
    labourDetails,
    matchingRows,
    newPath,
    rowsOfTab,
    sortRows,
    STOCK_TONE,
    stockStatus,
    TAB_LABEL,
    toRow,
    TYPE_LABEL,
    TYPE_TABS,
    TYPE_TONE,
    type InventoryRow,
    type TypeTab,
  } from "$lib/inventory";
  import { formatMoney } from "$lib/services";
  import type { CompleteAssembly } from "$lib/types/CompleteAssembly";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Labour } from "$lib/types/Labour";

  let rows = $state<InventoryRow[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let search = $state("");
  let activeTab = $state<TypeTab>("all");
  let lowStockOnly = $state(false);

  const list = (detail: string | null) => (detail === null ? [] : [detail]);

  onMount(async () => {
    try {
      const [items, boxes, labours, assemblies] = await Promise.all([
        invoke<Item[]>("read_item"),
        invoke<ItemBox[]>("read_item_box"),
        invoke<Labour[]>("read_labour"),
        invoke<CompleteAssembly[]>("read_complete_assembly"),
      ]);
      const itemNames = new Map(items.map((i) => [i.id, i.name]));
      rows = sortRows([
        ...items.map((i) => toRow("item", i)),
        ...boxes.map((b) => toRow("box", b, list(boxDetails(b, itemNames)))),
        ...labours.map((l) =>
          toRow("labour", l, list(labourDetails(l.duration))),
        ),
        // Services use effective price: manual price, else sum of items
        ...assemblies.map((a) =>
          toRow(
            "assembly",
            { ...a.assembly, price: a.effectivePrice, cost: a.calculatedCost },
            assemblyDetails(a.items),
          ),
        ),
      ]);
    } catch (e) {
      console.error(e);
      error = "Could not load the inventory. Try again.";
    } finally {
      loading = false;
    }
  });

  // Tab counts show search matches (design-components 3.1).
  const matches = $derived(matchingRows(rows, search, lowStockOnly));
  const counts = $derived(countByTab(matches));
  const visible = $derived(rowsOfTab(matches, activeTab));

  const tabLabel = (tab: TypeTab) => (tab === "all" ? "All" : TAB_LABEL[tab]);

  const emptyText = $derived.by(() => {
    if (loading) return "Loading…";
    if (search.trim() !== "") return `No items match "${search.trim()}".`;
    if (lowStockOnly) return "No items are low on stock.";
    return "No items.";
  });
</script>

<section class="inventory-screen">
  <div class="page-toolbar">
    <div class="search-input-wrapper">
      <span class="table-search-icon"><Icon name="search" size="sm" /></span>
      <input
        class="table-search-input"
        type="search"
        placeholder="Search items, SKU…"
        aria-label="Search items, SKU"
        bind:value={search}
      />
    </div>

    <div class="status-filter-bar">
      {#each TYPE_TABS as tab (tab)}
        {@const active = activeTab === tab}
        <button
          type="button"
          class={["filter-btn", { active }]}
          aria-pressed={active}
          onclick={() => (activeTab = tab)}
        >
          {tabLabel(tab)}
          {#if !loading}
            <span class={["count-chip", { "count-chip-accent": active }]}
              >{counts.get(tab) ?? 0}</span
            >
          {/if}
        </button>
      {/each}
    </div>

    <label class="switch-label">
      <input
        type="checkbox"
        class="switch"
        role="switch"
        bind:checked={lowStockOnly}
      />
      Low stock only
    </label>

    <a class="btn btn-primary" href={newPath("item")}>New item</a>
  </div>

  <div class="inventory-results data-table-container">
    <div class="table-scroll-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-narrow">ID</th>
            <th class="col-md">Type</th>
            <th>Name</th>
            <th class="col-sku">SKU</th>
            <th class="col-money cell-money">Price</th>
            <th class="col-money cell-money">Cost</th>
            <th class="col-narrow">In stock</th>
            <th>Details</th>
            <th class="col-narrow"
              ><span class="visually-hidden">Action</span></th
            >
          </tr>
        </thead>

        <tbody>
          {#each visible as row (row.key)}
            {@const status = stockStatus(row)}
            <tr
              class="inventory-row"
              onclick={() => goto(editPath(row.type, row.id))}
            >
              <td class="cell-muted">{row.id}</td>
              <td>
                <span class="status-pill status-pill-{TYPE_TONE[row.type]}"
                  >{TYPE_LABEL[row.type]}</span
                >
              </td>
              <td><span class="cell-primary-text">{row.name}</span></td>
              <td class="cell-muted">{row.sku ?? "—"}</td>
              <td class="cell-money">
                {#if row.price === null}
                  <span class="cell-sub-text">—</span>
                {:else}
                  {formatMoney(row.price)}
                {/if}
              </td>
              <td class="cell-money">
                {#if row.cost === null}
                  <span class="cell-sub-text">—</span>
                {:else}
                  {formatMoney(row.cost)}
                {/if}
              </td>
              <td>
                {#if row.quantity === null}
                  <span class="cell-sub-text">—</span>
                {:else if status}
                  <span class="status-text status-text-{STOCK_TONE[status]}"
                    >{row.quantity}</span
                  >
                {:else}
                  {row.quantity}
                {/if}
              </td>
              <td title={row.details.join("\n")}>
                {#if row.details.length === 0}
                  <span class="cell-sub-text">—</span>
                {:else}
                  {row.details[0]}
                  {#if row.details.length > 1}
                    <span class="cell-sub-text"
                      >+{row.details.length - 1} more</span
                    >
                  {/if}
                {/if}
              </td>
              <td class="col-action">
                <a
                  class="btn btn-secondary btn-sm"
                  href={editPath(row.type, row.id)}
                  onclick={(e) => e.stopPropagation()}>Edit</a
                >
              </td>
            </tr>
          {:else}
            <tr class="state-row">
              <td colspan="9">
                {#if error}
                  <Banner tone="error">{error}</Banner>
                {:else}
                  <p class="empty-state">{emptyText}</p>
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
  /* List page preset: page-top toolbar, then full-width table */
  .inventory-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    background: var(--bg-page);
  }

  .inventory-results {
    margin: var(--layout-page-padding) var(--layout-page-gutter);
    box-sizing: border-box;
  }
  .inventory-results :global(.table-scroll-wrap) {
    overflow-x: hidden;
  }
  .inventory-results :global(.data-table) {
    table-layout: fixed;
  }
  .inventory-results :global(.data-table th),
  .inventory-results :global(.data-table td) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Token widths; Name and Details share free width */
  .col-narrow {
    width: var(--table-col-narrow-width);
  }
  .col-sku {
    width: var(--table-col-sku-width);
  }
  .col-money {
    width: var(--table-col-money-width);
  }
  .col-md {
    width: var(--table-col-md-width);
  }
  .col-action {
    text-align: right;
  }

  .cell-muted {
    color: var(--text-muted);
  }

  .inventory-row {
    cursor: pointer;
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    border: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  /* Empty state or load error alone in rows (G14) */
  .inventory-results .state-row:hover {
    background: none;
  }
  .inventory-results .state-row td {
    padding: var(--space-12);
    white-space: normal;
  }
</style>
