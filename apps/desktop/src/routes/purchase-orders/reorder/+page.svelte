<script lang="ts">
  // "To reorder" view of purchase orders page (SS-260): items and boxes
  // below zero or low on stock, in groups by vendor.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Checkbox from "$lib/components/Checkbox.svelte";
  import PurchaseOrderViews from "$lib/components/PurchaseOrderViews.svelte";
  import Select, { type SelectOption } from "$lib/components/Select.svelte";
  import { TYPE_LABEL, TYPE_TONE } from "$lib/inventory";
  import {
    groupByVendor,
    quantityValid,
    reasonText,
    rowKey,
    type RowState,
    selectedVendorId,
    stateOf,
  } from "$lib/reorderList";
  import { formatMoney } from "$lib/services";
  import { poList } from "$lib/state/purchaseOrderList.svelte";
  import type { PurchaseOrder } from "$lib/types/PurchaseOrder";
  import type { ReorderReason } from "$lib/types/ReorderReason";
  import type { ReorderRow } from "$lib/types/ReorderRow";

  let rows = $state<ReorderRow[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);

  // Page state, not saved. Maps are replaced on each change, so $state sees it.
  let states = $state(new Map<string, RowState>());
  let overrides = $state(new Map<string, number>());

  onMount(async () => {
    // Count of "Orders" view; without it, view switch shows no count.
    invoke<PurchaseOrder[]>("read_purchase_order")
      .then((orders) => (poList.orderCount = orders.length))
      .catch(() => (poList.orderCount = null));
    try {
      rows = await invoke<ReorderRow[]>("read_reorder_list");
      poList.reorderCount = rows.length;
    } catch (e) {
      console.error(e);
      error = "Could not load the reorder list. Try again.";
    } finally {
      loading = false;
    }
  });

  const groups = $derived(groupByVendor(rows, overrides));

  function setState(row: ReorderRow, change: Partial<RowState>) {
    states = new Map(states).set(rowKey(row), {
      ...stateOf(row, states),
      ...change,
    });
  }

  function setVendor(row: ReorderRow, vendorId: number) {
    overrides = new Map(overrides).set(rowKey(row), vendorId);
  }

  // An emptied number input gives NaN.
  const quantityOf = (input: HTMLInputElement) =>
    Number.isNaN(input.valueAsNumber) ? null : input.valueAsNumber;

  const vendorOptions = (row: ReorderRow): SelectOption[] =>
    row.vendors.map((v) => ({
      value: v.vendorId,
      label: v.cost === null ? v.name : `${v.name} — ${formatMoney(v.cost)}`,
    }));

  const REASON_TONE: Record<ReorderReason, "critical" | "awaiting"> = {
    neededForOrders: "critical",
    lowStock: "awaiting",
  };

  const typeOf = (row: ReorderRow) => (row.kind === "item" ? "item" : "box");

  const summary = (group: ReorderRow[]) => {
    const checked = group.filter((r) => stateOf(r, states).checked).length;
    return `${checked} of ${group.length} selected`;
  };
</script>

<h1 class="visually-hidden">To reorder</h1>

<div class="page-toolbar">
  <PurchaseOrderViews active="reorder" />
</div>

<div class="reorder-results">
  <table class="data-table reorder-table">
    <thead>
      <tr>
        <th class="col-check"><span class="visually-hidden">Order</span></th>
        <th class="col-type">Type</th>
        <th>Name</th>
        <th class="col-sku">SKU</th>
        <th class="col-narrow">In stock</th>
        <th class="col-narrow">Low stock at</th>
        <th class="col-md">Reason</th>
        <th class="col-narrow">Qty</th>
        <th>Vendor</th>
      </tr>
    </thead>

    {#each groups as group (group.vendorId)}
      <tbody>
        <tr class="group-row">
          <td colspan="9">
            <div class="group-header">
              <span class="group-vendor">{group.vendorName}</span>
              <span class="group-summary">{summary(group.rows)}</span>
            </div>
          </td>
        </tr>

        {#each group.rows as row (rowKey(row))}
          {@const rowState = stateOf(row, states)}
          {@const type = typeOf(row)}
          <tr>
            <td class="col-check">
              <Checkbox
                checked={rowState.checked}
                ariaLabel="Order {row.name}"
                onchange={(checked) => setState(row, { checked })}
              />
            </td>
            <td>
              <span class="status-pill status-pill-{TYPE_TONE[type]}"
                >{TYPE_LABEL[type]}</span
              >
            </td>
            <td title={row.name}>
              <span class="cell-primary-text">{row.name}</span>
            </td>
            <td class="cell-muted">{row.sku?.trim() || "—"}</td>
            <td>
              <span class="status-text status-text-{REASON_TONE[row.reason]}"
                >{row.stock}</span
              >
              {#if row.kitNeed > 0}
                <span
                  class="cell-sub-text kit-need"
                  title="{row.kitNeed} needed for kits below zero"
                  >{row.kitNeed} for kits</span
                >
              {/if}
            </td>
            <td>
              {#if row.threshold === null}
                <span class="cell-sub-text">—</span>
              {:else}
                {row.threshold}
              {/if}
            </td>
            <td>
              <span class="status-text status-text-{REASON_TONE[row.reason]}"
                >{reasonText(row.reason)}</span
              >
            </td>
            <td>
              <input
                class="form-input qty-input-sm"
                type="number"
                min="1"
                step="1"
                aria-label="Quantity of {row.name}"
                aria-invalid={!quantityValid(rowState.quantity)}
                value={rowState.quantity}
                oninput={(e) =>
                  setState(row, { quantity: quantityOf(e.currentTarget) })}
              />
            </td>
            <td class="col-vendor">
              {#if row.vendors.length === 0}
                <Select
                  options={[]}
                  placeholder="No vendor links"
                  ariaLabel="Vendor of {row.name}"
                  disabled
                />
              {:else}
                <Select
                  options={vendorOptions(row)}
                  value={selectedVendorId(row, overrides)}
                  ariaLabel="Vendor of {row.name}"
                  onchange={(v) => setVendor(row, Number(v))}
                />
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    {:else}
      <tbody>
        <tr class="state-row">
          <td colspan="9">
            {#if error}
              <Banner tone="error">{error}</Banner>
            {:else}
              <p class="empty-state">
                {loading ? "Loading…" : "Nothing to reorder."}
              </p>
            {/if}
          </td>
        </tr>
      </tbody>
    {/each}
  </table>
</div>

<style>
  /* Card look of a Data table, without overflow clip: vendor Select list
     opens past table edge. */
  .reorder-results {
    margin: var(--layout-page-padding) var(--layout-page-gutter);
    box-sizing: border-box;
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-sm);
  }

  /* Fixed layout and ellipsis, so table never scrolls sideways */
  .reorder-table {
    table-layout: fixed;
  }
  .reorder-table th,
  .reorder-table td {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .reorder-table .col-vendor {
    overflow: visible;
  }

  /* Page toolbar is sticky already; header scrolls with rows */
  .reorder-table thead th {
    position: static;
  }
  .reorder-table thead th:first-child {
    border-top-left-radius: var(--radius-lg);
  }
  .reorder-table thead th:last-child {
    border-top-right-radius: var(--radius-lg);
  }

  /* Token widths; Name and Vendor share free width */
  .col-check {
    width: calc(
      var(--icon-size-md) + 2 * var(--space-12) + var(--border-width-status)
    );
  }
  .col-type {
    width: var(--table-col-type-width);
  }
  .col-sku {
    width: var(--table-col-sku-width);
  }
  .col-narrow {
    width: var(--table-col-narrow-width);
  }
  .col-md {
    width: var(--table-col-md-width);
  }

  .reorder-table td.col-check {
    line-height: 0;
  }

  .cell-muted {
    color: var(--text-muted);
  }

  .kit-need {
    display: block;
  }

  /* Group header (239:26854): vendor, summary, action */
  .reorder-table .group-row td {
    background: var(--surface-subtle);
  }
  .reorder-table .group-row:hover {
    background: none;
  }
  .group-header {
    display: flex;
    align-items: center;
    gap: var(--space-8);
  }
  .group-vendor {
    font-size: var(--text-sm);
    font-weight: var(--font-weight-bold);
    color: var(--text-title);
  }
  .group-summary {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  /* Empty state or load error alone in rows (G14) */
  .reorder-table .state-row:hover {
    background: none;
  }
  .reorder-table .state-row td {
    padding: var(--space-12);
    white-space: normal;
  }
</style>
