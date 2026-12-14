<script lang="ts">
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import Select, { type SelectOption } from "$lib/components/Select.svelte";
  import {
    EDITABLE_STATUS,
    loadPoStatuses,
    statusName,
    statusVariantOf,
  } from "$lib/purchaseOrderStatus";
  import type { CompletePurchaseOrder } from "$lib/types/CompletePurchaseOrder";
  import type { PoStatus } from "$lib/types/PoStatus";
  import type { PurchaseOrder } from "$lib/types/PurchaseOrder";
  import type { Vendor } from "$lib/types/Vendor";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";

  // One item or item box on the order. `name` and `sku` are only for display.
  type LineKind = "item" | "itemBox";
  type Line = {
    kind: LineKind;
    id: number;
    name: string;
    sku: string | null;
    quantity: number | null; // null while the quantity input is empty
  };

  // Editable copy of the order.
  type Draft = {
    name: string;
    vendorId: number | null;
    orderDate: string;
    arrivalDate: string;
    statusId: number;
    lines: Line[];
  };

  let complete = $state<CompletePurchaseOrder | null>(null);
  const po = $derived(complete?.purchaseOrder ?? null);
  let vendor = $state<Vendor | null>(null);
  let statuses = $state<PoStatus[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);

  let draft = $state<Draft | null>(null);
  let vendors = $state<Vendor[]>([]);
  let items = $state<Item[]>([]);
  let itemBoxes = $state<ItemBox[]>([]);
  let saving = $state(false);
  let saveError = $state<string | null>(null);

  const num = (v: number | null | undefined) =>
    v === null || v === undefined ? null : Number(v);

  const lineKey = (kind: LineKind, id: number) => `${kind}:${id}`;

  // Items first, then item boxes, each in the order the backend sends
  // (sorted by name).
  const toLines = (c: CompletePurchaseOrder): Line[] => [
    ...c.items.map(({ item, quantity }) => ({
      kind: "item" as const,
      id: Number(item.id),
      name: item.name,
      sku: item.sku,
      quantity: Number(quantity),
    })),
    ...c.itemBoxes.map(({ itemBox, quantity }) => ({
      kind: "itemBox" as const,
      id: Number(itemBox.id),
      name: itemBox.name,
      sku: itemBox.sku,
      quantity: Number(quantity),
    })),
  ];

  const toDraft = (c: CompletePurchaseOrder): Draft => ({
    name: c.purchaseOrder.name ?? "",
    vendorId: num(c.purchaseOrder.vendorId),
    orderDate: c.purchaseOrder.orderDate ?? "",
    arrivalDate: c.purchaseOrder.arrivalDate ?? "",
    statusId: Number(c.purchaseOrder.statusId),
    lines: toLines(c),
  });

  // Guards against a slow earlier response overwriting a newer one.
  let loadToken = 0;

  async function load(id: number) {
    const token = ++loadToken;
    loading = true;
    error = null;
    try {
      if (!Number.isInteger(id)) throw new Error("Invalid purchase order id");

      const [order, s] = await Promise.all([
        invoke<CompletePurchaseOrder | null>(
          "read_one_complete_purchase_order",
          { id },
        ),
        loadPoStatuses(),
      ]);
      if (!order) throw new Error(`Purchase order ${id} not found`);

      const vendorId = order.purchaseOrder.vendorId;
      const v =
        vendorId === null
          ? null
          : await invoke<Vendor | null>("read_one_vendor", {
              id: Number(vendorId),
            });

      if (token !== loadToken) return;
      statuses = s;
      complete = order;
      vendor = v;
      draft = toDraft(order);
    } catch (e) {
      if (token !== loadToken) return;
      complete = vendor = draft = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  // "/purchase-orders/temp-<uuid>" is an unsaved draft: nothing exists in the
  // database until the user clicks "Create".
  const TEMP_PREFIX = "temp-";
  const isNew = $derived(page.params.id?.startsWith(TEMP_PREFIX) ?? false);

  // A new order starts with the editable ("Pending") status, so the statuses
  // must be read first to know its id.
  async function initNew() {
    const token = ++loadToken; // drop any in-flight load
    loading = true;
    error = null;
    try {
      const s = await loadPoStatuses();
      const pending = s.find((st) => st.name === EDITABLE_STATUS);
      if (!pending)
        throw new Error(`The status "${EDITABLE_STATUS}" does not exist`);

      if (token !== loadToken) return;
      const blank: CompletePurchaseOrder = {
        purchaseOrder: {
          id: 0,
          orderId: "New purchase order",
          name: "",
          vendorId: null,
          orderDate: "",
          arrivalDate: null,
          statusId: pending.id,
        },
        items: [],
        itemBoxes: [],
      };
      statuses = s;
      complete = blank;
      vendor = null;
      draft = toDraft(blank);
    } catch (e) {
      if (token !== loadToken) return;
      complete = vendor = draft = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  // Re-runs only when the :id route param changes. The body is untracked so
  // the state it reads and writes (complete, draft, …) can't re-trigger it
  // and reset the form while the user is typing.
  $effect(() => {
    const id = page.params.id;
    untrack(() => {
      saveError = null;
      if (id?.startsWith(TEMP_PREFIX)) initNew();
      else load(Number(id));
    });
  });

  // Name of the saved status (not the one picked in the form).
  const status = $derived(statusName(statuses, po?.statusId));
  const variant = $derived(statusVariantOf(status));
  const editable = $derived(status === EDITABLE_STATUS);

  // The dropdown options are only needed when the form is editable.
  let optionsLoaded = false;
  $effect(() => {
    if (!editable || optionsLoaded) return;
    optionsLoaded = true;
    Promise.all([
      invoke<Vendor[]>("read_vendor"),
      invoke<Item[]>("read_item"),
      invoke<ItemBox[]>("read_item_box"),
    ])
      .then(([v, i, b]) => {
        vendors = v;
        items = i;
        itemBoxes = b;
      })
      .catch((e) => {
        optionsLoaded = false;
        saveError = String(e);
      });
  });

  const quantityValid = (q: number | null) =>
    q !== null && Number.isInteger(q) && q >= 1;

  const dirty = $derived(
    !!complete &&
      !!draft &&
      JSON.stringify(draft) !== JSON.stringify(toDraft(complete)),
  );
  const valid = $derived(
    !!draft &&
      draft.name.trim() !== "" &&
      draft.orderDate.trim() !== "" &&
      draft.lines.every((l) => quantityValid(l.quantity)),
  );

  // ---- Adding and removing lines ----------------------------------------

  // Value of the "add" picker: "item:<id>" or "itemBox:<id>", or null.
  let newLine = $state<number | string | null>(null);
  let newLineQuantity = $state<number | null>(1);

  // Items and boxes already on the order can't be added a second time.
  const onOrder = $derived(
    new Set(draft?.lines.map((l) => lineKey(l.kind, l.id)) ?? []),
  );

  const lineOption = (
    kind: LineKind,
    source: Item | ItemBox,
    group: string,
  ): SelectOption => {
    const key = lineKey(kind, Number(source.id));
    return {
      value: key,
      label: source.name,
      hint: source.sku?.trim() || undefined,
      group,
      disabled: onOrder.has(key),
    };
  };

  const lineOptions = $derived<SelectOption[]>([
    ...items.map((i) => lineOption("item", i, "Items")),
    ...itemBoxes.map((b) => lineOption("itemBox", b, "Boxes")),
  ]);

  const vendorOptions = $derived<SelectOption[]>([
    { value: null, label: "—" },
    ...vendors.map((v) => ({ value: Number(v.id), label: v.name })),
  ]);

  const statusOptions = $derived<SelectOption[]>(
    statuses.map((s) => ({ value: Number(s.id), label: s.name })),
  );

  function addLine() {
    if (!draft || newLine === null || !quantityValid(newLineQuantity)) return;
    const key = String(newLine);
    const [kind, rawId] = key.split(":") as [LineKind, string];
    const id = Number(rawId);
    const source =
      kind === "item"
        ? items.find((i) => Number(i.id) === id)
        : itemBoxes.find((b) => Number(b.id) === id);
    if (!source || onOrder.has(key)) return;

    draft.lines.push({
      kind,
      id,
      name: source.name,
      sku: source.sku,
      quantity: newLineQuantity,
    });
    newLine = null;
    newLineQuantity = 1;
  }

  function removeLine(index: number) {
    draft?.lines.splice(index, 1);
  }

  // ---- Saving -------------------------------------------------------------

  // Body of create_complete_purchase_order / update_complete_purchase_order.
  const toInput = (d: Draft, id: number, orderId: string) => {
    const linesOf = (kind: LineKind) =>
      d.lines
        .filter((l) => l.kind === kind)
        .map((l) => ({ id: l.id, quantity: l.quantity }));
    return {
      purchaseOrder: {
        id,
        orderId,
        name: d.name.trim(),
        vendorId: d.vendorId,
        orderDate: d.orderDate,
        arrivalDate: d.arrivalDate.trim() || null,
        statusId: d.statusId,
      },
      items: linesOf("item"),
      itemBoxes: linesOf("itemBox"),
    };
  };

  // Next "PO-<year>-NNN" after the highest existing one for that year.
  async function nextOrderId(): Promise<string> {
    const year = new Date().getFullYear();
    const prefix = `PO-${year}-`;
    const existing = await invoke<PurchaseOrder[]>("read_purchase_order");
    const max = existing.reduce((m, o) => {
      if (!o.orderId.startsWith(prefix)) return m;
      const n = parseInt(o.orderId.slice(prefix.length), 10);
      return Number.isNaN(n) ? m : Math.max(m, n);
    }, 0);
    return `${prefix}${String(max + 1).padStart(3, "0")}`;
  }

  async function create() {
    if (!draft || !valid) return;
    saving = true;
    saveError = null;
    try {
      const orderId = await nextOrderId();
      const id = await invoke<number>("create_complete_purchase_order", {
        order: toInput(draft, 0, orderId),
      });
      await goto(`/purchase-orders/${id}`, { replaceState: true });
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  // A new order goes back to the list; an existing one drops its changes.
  function cancel() {
    if (isNew) goto("/purchase-orders");
    else if (complete) draft = toDraft(complete);
    saveError = null;
  }

  async function save() {
    if (isNew) return create();
    if (!po || !draft || !dirty || !valid) return;
    saving = true;
    saveError = null;
    try {
      await invoke("update_complete_purchase_order", {
        order: toInput(draft, Number(po.id), po.orderId),
      });
      await load(Number(po.id)); // re-read so the page reflects what was saved
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }
</script>

<!-- Contents table (C16): own card look, below form card. Add line sits at
     top, so a large order needs no scroll to add a line. -->
{#snippet linesTable(lines: Line[], canEdit: boolean)}
  <div class="data-table-container po-lines">
    <h2 class="card-title po-lines-title">Contents</h2>
    <table class="data-table">
      <thead>
        <tr>
          <th class="col-type">Type</th>
          <th>Name</th>
          <th class="col-sku">SKU</th>
          <th class="col-narrow cell-money">Qty</th>
          {#if canEdit}<th class="col-narrow"></th>{/if}
        </tr>
      </thead>
      <tbody>
        {#if canEdit}
          <tr class="po-add-line">
            <td colspan="3">
              <Select
                options={lineOptions}
                bind:value={newLine}
                placeholder="Add an item or box…"
                ariaLabel="Item or box to add"
              />
            </td>
            <td class="cell-money">
              <input
                class="form-input qty-input"
                aria-invalid={!quantityValid(newLineQuantity)}
                type="number"
                min="1"
                step="1"
                aria-label="Quantity to add"
                bind:value={newLineQuantity}
                onkeydown={(e) => {
                  // Enter adds the line instead of submitting the whole form.
                  if (e.key === "Enter") {
                    e.preventDefault();
                    addLine();
                  }
                }}
              />
            </td>
            <td class="col-action">
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                disabled={newLine === null || !quantityValid(newLineQuantity)}
                onclick={addLine}
              >
                Add
              </button>
            </td>
          </tr>
        {/if}
        {#each lines as line, index (lineKey(line.kind, line.id))}
          <tr>
            <td class="cell-sub-text">
              {line.kind === "item" ? "Item" : "Box"}
            </td>
            <td><span class="cell-primary-text">{line.name}</span></td>
            <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
            <td class="cell-money">
              {#if canEdit && draft}
                <input
                  class="form-input qty-input"
                  aria-invalid={!quantityValid(line.quantity)}
                  type="number"
                  min="1"
                  step="1"
                  aria-label="Quantity of {line.name}"
                  bind:value={draft.lines[index].quantity}
                />
              {:else}
                {line.quantity}
              {/if}
            </td>
            {#if canEdit}
              <td class="col-action">
                <button
                  type="button"
                  class="icon-btn icon-btn-ghost icon-btn-sm"
                  aria-label="Remove {line.name}"
                  title="Remove"
                  onclick={() => removeLine(index)}
                >
                  <Icon name="close" />
                </button>
              </td>
            {/if}
          </tr>
        {:else}
          <tr>
            <td colspan={canEdit ? 5 : 4}>
              <p class="empty-state">No items on this order.</p>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/snippet}

{#snippet statusField()}
  {#if draft}
    <dt><label class="input-label" for="po-status">Status</label></dt>
    <dd>
      <Select
        id="po-status"
        options={statusOptions}
        value={draft.statusId}
        onchange={(v) => {
          if (draft) draft.statusId = Number(v);
        }}
      />
    </dd>
  {/if}
{/snippet}

{#snippet dateInput(id: string, field: "orderDate" | "arrivalDate", required: boolean)}
  {#if draft}
    <div class="date-field">
      <input
        {id}
        class="form-input"
        aria-invalid={required && draft[field].trim() === ""}
        type="date"
        bind:value={draft[field]}
        {required}
      />
      <span class="date-icon"><Icon name="calendar" size="sm" /></span>
    </div>
  {/if}
{/snippet}

{#snippet actions()}
  <button
    type="button"
    class="btn btn-danger"
    disabled={saving}
    onclick={cancel}
  >
    Cancel
  </button>
  <button
    type="submit"
    form="po-form"
    class="btn btn-success"
    disabled={saving || !valid || (!isNew && !dirty)}
  >
    {saving ? "Saving…" : isNew ? "Create" : "Save"}
  </button>
{/snippet}

{#snippet statusPill()}
  {#if status}
    <span class="status-pill {variant ? `status-pill-${variant}` : ''}">
      {status}
    </span>
  {/if}
{/snippet}

<section class="po-detail">
  {#if loading && !complete}
    <PageHeader
      backHref="/purchase-orders"
      backLabel="Back to purchase orders"
      showTitle={false}
    />
    <p class="empty-state">Loading…</p>
  {:else if error}
    <PageHeader
      backHref="/purchase-orders"
      backLabel="Back to purchase orders"
      showTitle={false}
    />
    <Banner tone="error">{error}</Banner>
  {:else if complete && po && draft}
    <PageHeader
      backHref="/purchase-orders"
      backLabel="Back to purchase orders"
      title={po.orderId}
      status={statusPill}
      {actions}
    />

    {#if saveError}
      <Banner tone="error">{saveError}</Banner>
    {/if}

    <form
      id="po-form"
      class="po-form"
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <div class="card card-pad-md">
        <dl class="form-grid">
          {#if editable}
            <dt><label class="input-label" for="po-name">Name</label></dt>
            <dd>
              <input
                id="po-name"
                class="form-input"
                aria-invalid={draft.name.trim() === ""}
                bind:value={draft.name}
                required
              />
            </dd>

            <dt><label class="input-label" for="po-vendor">Vendor</label></dt>
            <dd>
              <Select
                id="po-vendor"
                options={vendorOptions}
                value={draft.vendorId}
                onchange={(v) => {
                  if (draft) draft.vendorId = v === null ? null : Number(v);
                }}
              />
            </dd>

            <dt><label class="input-label" for="po-ordered">Ordered</label></dt>
            <dd>{@render dateInput("po-ordered", "orderDate", true)}</dd>

            <dt><label class="input-label" for="po-arrival">Arrival</label></dt>
            <dd>{@render dateInput("po-arrival", "arrivalDate", false)}</dd>
          {:else}
            <!-- Only the status can change once an order is no longer Pending. -->
            {#if po.name?.trim()}
              <dt class="input-label">Name</dt>
              <dd class="field-value">{po.name}</dd>
            {/if}

            {#if vendor?.name?.trim()}
              <dt class="input-label">Vendor</dt>
              <dd class="field-value">{vendor.name}</dd>
            {/if}

            {#if po.orderDate?.trim()}
              <dt class="input-label">Ordered</dt>
              <dd class="field-value">{po.orderDate}</dd>
            {/if}

            {#if po.arrivalDate?.trim()}
              <dt class="input-label">Arrival</dt>
              <dd class="field-value">{po.arrivalDate}</dd>
            {/if}
          {/if}

          {@render statusField()}
        </dl>
      </div>

      {#if editable}
        {@render linesTable(draft.lines, true)}
      {:else}
        {@render linesTable(toLines(complete), false)}
      {/if}
    </form>
  {/if}
</section>

<style>
  /* Detail page: max width, page padding and gutter */
  .po-detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    box-sizing: border-box;
    width: 100%;
    max-width: var(--layout-detail-max-width);
    margin: 0 auto;
    padding: var(--layout-page-padding) var(--layout-page-gutter);
  }
  .po-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }

  /* Form grid, inline layout: label left, field right */
  .form-grid {
    display: grid;
    grid-template-columns: max-content 1fr;
    align-items: center;
    gap: var(--space-12) var(--space-24);
    margin: var(--space-8) 0;
  }
  dt {
    display: flex;
  }
  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  dd .form-input {
    width: 100%;
  }
  /* Read-only field: value text, no box */
  .field-value {
    font-size: var(--text-sm);
    color: var(--text-title);
  }

  /* Date field: native picker button is hidden under a calendar icon */
  .date-field {
    position: relative;
  }
  .date-field .form-input {
    position: relative;
    padding-right: var(--control-addon-width);
  }
  .date-field .form-input::-webkit-calendar-picker-indicator {
    position: absolute;
    top: 0;
    right: 0;
    width: var(--control-addon-width);
    height: 100%;
    margin: 0;
    padding: 0;
    opacity: 0;
    cursor: pointer;
  }
  .date-icon {
    position: absolute;
    top: 50%;
    right: var(--space-12);
    display: flex;
    color: var(--text-muted);
    transform: translateY(-50%);
    pointer-events: none;
  }

  /* Contents table. Visible overflow, so open line picker list is not cut. */
  .po-lines {
    overflow: visible;
  }
  .po-lines-title {
    margin: 0;
    padding: var(--space-12) var(--space-12) var(--space-8);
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
  .col-action {
    text-align: right;
  }
  /* Number field sm */
  .qty-input {
    width: var(--field-qty-width);
    height: var(--control-height-sm);
    text-align: right;
  }
</style>
