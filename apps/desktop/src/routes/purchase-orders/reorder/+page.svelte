<script lang="ts">
  // "To reorder" view of purchase orders page (SS-260): items and boxes
  // below zero or low on stock, in groups by vendor. SS-263: "On order"
  // counts open purchase orders that arrive in time.
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Checkbox from "$lib/components/Checkbox.svelte";
  import Dialog from "$lib/components/Dialog.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PurchaseOrderViews from "$lib/components/PurchaseOrderViews.svelte";
  import ReorderSourcesPopover from "$lib/components/ReorderSourcesPopover.svelte";
  import Select, { type SelectOption } from "$lib/components/Select.svelte";
  import { TYPE_LABEL, TYPE_TONE } from "$lib/inventory";
  import { nextOrderId } from "$lib/purchaseOrders";
  import {
    canCreatePurchaseOrder,
    groupByVendor,
    quantityValid,
    reasonText,
    reorderCount,
    reorderPurchaseOrder,
    rowKey,
    type RowState,
    selectedVendorId,
    stateOf,
    type VendorGroup,
    visibleRows,
  } from "$lib/reorderList";
  import { formatMoney } from "$lib/services";
  import { poList } from "$lib/state/purchaseOrderList.svelte";
  import type { PurchaseOrder } from "$lib/types/PurchaseOrder";
  import type { ReorderReason } from "$lib/types/ReorderReason";
  import type { ReorderRow } from "$lib/types/ReorderRow";
  import type { Vendor } from "$lib/types/Vendor";

  let rows = $state<ReorderRow[]>([]);
  let vendors = $state<Vendor[]>([]);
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
      [rows, vendors] = await Promise.all([
        invoke<ReorderRow[]>("read_reorder_list"),
        invoke<Vendor[]>("read_vendor"),
      ]);
      poList.reorderCount = reorderCount(rows);
    } catch (e) {
      console.error(e);
      error = "Could not load the reorder list. Try again.";
    } finally {
      loading = false;
    }
  });

  // Covered rows (SS-263) hide unless switch is on.
  let showCovered = $state(false);
  const groups = $derived(
    groupByVendor(visibleRows(rows, showCovered), overrides),
  );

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

  // Sources popover (SS-263): row and box of its info button.
  let sources = $state<{ key: string; row: ReorderRow; box: DOMRect } | null>(
    null,
  );

  function toggleSources(row: ReorderRow, button: HTMLElement) {
    const key = rowKey(row);
    sources =
      sources?.key === key
        ? null
        : { key, row, box: button.getBoundingClientRect() };
  }

  // ---- Create PO ------------------------------------------------------------

  let creating = $state(false);
  let createError = $state<string | null>(null);
  // "No vendor" group that waits for a vendor in dialog
  let vendorless = $state<VendorGroup | null>(null);
  let dialogVendorId = $state<number | null>(null);

  const vendorChoices = $derived<SelectOption[]>(
    vendors.map((v) => ({ value: v.id, label: v.name })),
  );

  // Local date, YYYY-MM-DD
  function today(): string {
    const d = new Date();
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  }

  function startCreate(group: VendorGroup) {
    if (group.vendorId === null) {
      dialogVendorId = null;
      vendorless = group;
    } else {
      createPurchaseOrder({ id: group.vendorId, name: group.vendorName }, group);
    }
  }

  function confirmVendor() {
    const vendor = vendors.find((v) => v.id === dialogVendorId);
    if (vendorless && vendor) createPurchaseOrder(vendor, vendorless);
  }

  // One Pending PO with checked rows of group, then it opens.
  async function createPurchaseOrder(
    vendor: Pick<Vendor, "id" | "name">,
    group: VendorGroup,
  ) {
    if (creating) return;
    creating = true;
    createError = null;
    try {
      const order = reorderPurchaseOrder(
        vendor,
        group.rows,
        states,
        await nextOrderId(),
        today(),
      );
      const id = await invoke<number>("create_complete_purchase_order", {
        order,
      });
      await goto(`/purchase-orders/${id}`);
    } catch (e) {
      vendorless = null;
      createError = `Could not create the purchase order: ${e instanceof Error ? e.message : String(e)}`;
    } finally {
      creating = false;
    }
  }

  const summary = (group: ReorderRow[]) => {
    const checked = group.filter((r) => stateOf(r, states).checked).length;
    return `${checked} of ${group.length} selected`;
  };
</script>

<h1 class="visually-hidden">To reorder</h1>

<div class="page-toolbar">
  <PurchaseOrderViews active="reorder" />
  <label class="switch-label">
    <input
      type="checkbox"
      class="switch"
      role="switch"
      bind:checked={showCovered}
    />
    Show covered
  </label>
</div>

{#if createError}
  <div class="reorder-messages">
    <Banner tone="error">{createError}</Banner>
  </div>
{/if}

<div class="reorder-results">
  <table class="data-table reorder-table">
    <thead>
      <tr>
        <th class="col-check"><span class="visually-hidden">Order</span></th>
        <th class="col-type">Type</th>
        <th>Name</th>
        <th class="col-narrow">In stock</th>
        <th class="col-narrow">Low stock at</th>
        <th class="col-narrow">On order</th>
        <th class="col-md">Reason</th>
        <th class="col-narrow">Qty</th>
        <th>Vendor</th>
        <th class="col-narrow"><span class="visually-hidden">Sources</span></th>
      </tr>
    </thead>

    {#each groups as group (group.vendorId)}
      <tbody>
        <tr class="group-row">
          <td colspan="10">
            <div class="group-header">
              <span class="group-vendor">{group.vendorName}</span>
              <span class="group-summary">{summary(group.rows)}</span>
              <button
                type="button"
                class="btn btn-primary btn-sm"
                disabled={creating ||
                  !canCreatePurchaseOrder(group.rows, states)}
                onclick={() => startCreate(group)}>Create PO</button
              >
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
              {#if row.sku?.trim()}
                <span class="cell-sub-text name-sku">{row.sku.trim()}</span>
              {/if}
            </td>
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
              {#if row.openOrders.length === 0}
                <span class="cell-sub-text">—</span>
              {:else}
                {row.onOrder}
              {/if}
            </td>
            <td>
              {#if row.covered}
                <span class="status-text status-text-completed">Covered</span>
              {:else}
                <span
                  class="status-text status-text-{REASON_TONE[row.reason]}"
                  >{reasonText(row.reason)}</span
                >
              {/if}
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
            <td class="col-sources">
              <button
                type="button"
                class="icon-btn icon-btn-ghost icon-btn-sm"
                aria-label="Sources of {row.name}"
                aria-expanded={sources?.key === rowKey(row)}
                onclick={(e) => {
                  e.stopPropagation();
                  toggleSources(row, e.currentTarget);
                }}><Icon name="info" /></button
              >
            </td>
          </tr>
        {/each}
      </tbody>
    {:else}
      <tbody>
        <tr class="state-row">
          <td colspan="10">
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

{#if sources}
  <ReorderSourcesPopover
    row={sources.row}
    anchor={sources.box}
    onclose={() => (sources = null)}
  />
{/if}

{#if vendorless}
  <Dialog
    title="Select a vendor"
    confirmLabel="Create PO"
    confirmDisabled={dialogVendorId === null}
    busy={creating}
    onconfirm={confirmVendor}
    oncancel={() => (vendorless = null)}
  >
    <div class="vendor-dialog">
      <p>These items have no vendor link. Select a vendor for this order.</p>
      <div class="vendor-field">
        <label class="input-label" for="reorder-vendor">Vendor</label>
        <Select
          id="reorder-vendor"
          options={vendorChoices}
          placeholder="Select a vendor…"
          value={dialogVendorId}
          disabled={creating}
          onchange={(v) => (dialogVendorId = v === null ? null : Number(v))}
        />
      </div>
    </div>
  </Dialog>
{/if}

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
  .col-narrow {
    width: var(--table-col-narrow-width);
  }
  .col-md {
    width: var(--table-col-md-width);
  }

  .reorder-table td.col-check,
  .reorder-table td.col-sources {
    line-height: 0;
  }

  .kit-need,
  .name-sku {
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

  /* Banner sits under toolbar, above table */
  .reorder-messages {
    padding: var(--layout-page-padding) var(--layout-page-gutter) 0;
  }

  .vendor-dialog {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }
  .vendor-dialog p {
    margin: 0;
  }
  .vendor-field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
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
