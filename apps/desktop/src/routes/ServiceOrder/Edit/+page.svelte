<script lang="ts">
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import {
    STATUS_FINISHED,
    STATUS_WAITING,
    loadSoStatuses,
    statusName,
    statusVariantOf,
  } from "$lib/serviceOrderStatus";
  import { soNotice } from "$lib/state/serviceOrderNotice.svelte";
  import Banner from "$lib/components/Banner.svelte";
  import Dialog from "$lib/components/Dialog.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import Select, { type SelectOption } from "$lib/components/Select.svelte";
  import type { ServiceOrder } from "$lib/types/ServiceOrder";
  import type { CompleteServiceOrder } from "$lib/types/CompleteServiceOrder";
  import type { CompleteServiceOrderInput } from "$lib/types/CompleteServiceOrderInput";
  import type { ServiceOrderSaveResult } from "$lib/types/ServiceOrderSaveResult";
  import type { SoStatus } from "$lib/types/SoStatus";
  import type { Item } from "$lib/types/Item";
  import type { Labour } from "$lib/types/Labour";
  import type { Assembly } from "$lib/types/Assembly";
  import type { Employee } from "$lib/types/Employee";
  import type { Customer } from "$lib/types/Customer";

  // /ServiceOrder/Edit?id=<id> edits an existing order;
  // /ServiceOrder/Edit (no id) creates a new one.

  // One item, labour or assembly on the order. `name` and `sku` are only for
  // display.
  type LineKind = "item" | "labour" | "assembly";
  type Line = {
    kind: LineKind;
    id: number;
    name: string;
    sku: string | null;
    quantity: number | null; // also null while the quantity input is empty
  };

  const KIND_LABEL: Record<LineKind, string> = {
    item: "Item",
    labour: "Labour",
    assembly: "Assembly",
  };
  const GROUP_LABEL: Record<LineKind, string> = {
    item: "Items",
    labour: "Labour",
    assembly: "Assemblies",
  };
  const KINDS: LineKind[] = ["item", "labour", "assembly"];

  // Editable copy of the order: the fields on the Figma create/edit screen
  // plus the status. Dates and notes are "" while empty so they can bind to
  // inputs.
  type Draft = {
    dateCreated: string;
    dateDue: string;
    employeeId: number | null;
    customerId: number | null;
    notesInternal: string;
    notesReceipt: string;
    statusId: number;
    lines: Line[];
  };

  const today = () => new Date().toISOString().slice(0, 10);

  const blankOrder = (): CompleteServiceOrder => ({
    serviceOrder: {
      id: 0,
      dateCreated: today(),
      dateDue: null,
      employeeId: null,
      customerId: null,
      notesReceipt: null,
      notesInternal: null,
      statusId: STATUS_WAITING,
    },
    items: [],
    labours: [],
    assemblies: [],
  });

  // Items, then labour, then assemblies, each sorted by name by the backend.
  const toLines = (c: CompleteServiceOrder): Line[] => [
    ...c.items.map(({ item, quantity }) => ({
      kind: "item" as const,
      id: item.id,
      name: item.name,
      sku: item.sku,
      quantity,
    })),
    ...c.labours.map(({ labour, quantity }) => ({
      kind: "labour" as const,
      id: labour.id,
      name: labour.name,
      sku: labour.sku,
      quantity,
    })),
    ...c.assemblies.map(({ assembly, quantity }) => ({
      kind: "assembly" as const,
      id: assembly.id,
      name: assembly.name,
      sku: assembly.sku,
      quantity,
    })),
  ];

  const toDraft = (c: CompleteServiceOrder): Draft => ({
    dateCreated: c.serviceOrder.dateCreated ?? "",
    dateDue: c.serviceOrder.dateDue ?? "",
    employeeId: c.serviceOrder.employeeId,
    customerId: c.serviceOrder.customerId,
    notesInternal: c.serviceOrder.notesInternal ?? "",
    notesReceipt: c.serviceOrder.notesReceipt ?? "",
    statusId: c.serviceOrder.statusId,
    lines: toLines(c),
  });

  // Body of create_complete_service_order / update_complete_service_order.
  const toInput = (id: number, d: Draft): CompleteServiceOrderInput => {
    const linesOf = (kind: LineKind) =>
      d.lines
        .filter((l) => l.kind === kind)
        .map((l) => ({ id: l.id, quantity: l.quantity ?? 1 }));
    const serviceOrder: ServiceOrder = {
      id,
      dateCreated: d.dateCreated,
      dateDue: d.dateDue.trim() || null,
      employeeId: d.employeeId,
      customerId: d.customerId,
      notesInternal: d.notesInternal.trim() || null,
      notesReceipt: d.notesReceipt.trim() || null,
      statusId: d.statusId,
    };
    return {
      serviceOrder,
      items: linesOf("item"),
      labours: linesOf("labour"),
      assemblies: linesOf("assembly"),
    };
  };

  let complete = $state<CompleteServiceOrder | null>(null);
  const order = $derived(complete?.serviceOrder ?? null);
  let draft = $state<Draft | null>(null);
  let statuses = $state<SoStatus[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let saving = $state(false);
  let saveError = $state<string | null>(null);

  let items = $state<Item[]>([]);
  let labours = $state<Labour[]>([]);
  let assemblies = $state<Assembly[]>([]);
  let employees = $state<Employee[]>([]);
  let customers = $state<Customer[]>([]);

  const idParam = $derived(page.url.searchParams.get("id"));
  const isNew = $derived(idParam === null);

  // Status of the saved order (not the one picked in the form). A finished
  // order is read-only.
  const savedStatus = $derived(statusName(statuses, order?.statusId));
  const variant = $derived(statusVariantOf(order?.statusId));
  const locked = $derived(!isNew && order?.statusId === STATUS_FINISHED);

  // Guards against a slow earlier response overwriting a newer one.
  let loadToken = 0;

  async function load(id: number) {
    const token = ++loadToken;
    loading = true;
    error = null;
    try {
      if (!Number.isInteger(id)) throw new Error("Invalid service order id");
      const found = await invoke<CompleteServiceOrder | null>(
        "read_one_complete_service_order",
        { id },
      );
      if (!found) throw new Error(`Service order ${id} not found`);
      if (token !== loadToken) return;
      complete = found;
      draft = toDraft(found);
      resetDates();
    } catch (e) {
      if (token !== loadToken) return;
      complete = draft = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  function initNew() {
    ++loadToken; // drop any in-flight load
    complete = blankOrder();
    draft = toDraft(complete);
    resetDates();
    error = null;
    loading = false;
  }

  // Re-runs only when the ?id changes. The body is untracked so the state it
  // writes can't re-trigger it and reset the form while the user is typing.
  $effect(() => {
    const id = idParam;
    untrack(() => {
      saveError = null;
      if (id === null) initNew();
      else load(Number(id));
    });
  });

  // Dropdown options.
  $effect(() => {
    Promise.all([
      invoke<Item[]>("read_item"),
      invoke<Labour[]>("read_labour"),
      invoke<Assembly[]>("read_assembly"),
      invoke<Employee[]>("read_employee"),
      invoke<Customer[]>("read_customer"),
      loadSoStatuses(),
    ])
      .then(([i, l, a, e, c, s]) => {
        items = i;
        labours = l;
        assemblies = a;
        employees = e;
        customers = c;
        statuses = s;
      })
      .catch((e) => (saveError = String(e)));
  });

  const statusOptions = $derived<SelectOption[]>(
    statuses.map((s) => ({ value: s.id, label: s.name })),
  );
  const employeeOptions = $derived<SelectOption[]>([
    { value: null, label: "—" },
    ...employees.map((e) => ({
      value: e.id,
      label: `${e.name} (${e.employeeNumber})`,
    })),
  ]);
  const customerOptions = $derived<SelectOption[]>([
    { value: null, label: "—" },
    ...customers.map((c) => ({ value: c.id, label: c.name })),
  ]);

  const quantityValid = (q: number | null) =>
    q !== null && Number.isInteger(q) && q >= 1;
  const lineValid = (l: Line) => quantityValid(l.quantity);

  // A date input holding something that isn't a real date (like 06-31) or is
  // out of range reports its value as "", the same as an empty field. So the
  // draft alone can't tell "cleared" from "invalid": ask the input itself.
  type DateField = "dateCreated" | "dateDue";
  let badDates = $state<Record<DateField, boolean>>({
    dateCreated: false,
    dateDue: false,
  });
  const checkDate = (field: DateField) => (e: Event) => {
    badDates[field] = !(e.currentTarget as HTMLInputElement).validity.valid;
  };
  const resetDates = () => {
    badDates = { dateCreated: false, dateDue: false };
  };
  const MAX_DATE = "9999-12-31";

  // An invalid date counts as a change, so Cancel has something to discard
  // while Save stays disabled.
  const dirty = $derived(
    !!complete &&
      !!draft &&
      (badDates.dateCreated ||
        badDates.dateDue ||
        JSON.stringify(draft) !== JSON.stringify(toDraft(complete))),
  );
  // date_created is the only NOT NULL column.
  const valid = $derived(
    !!draft &&
      draft.dateCreated.trim() !== "" &&
      !badDates.dateCreated &&
      !badDates.dateDue &&
      draft.lines.every(lineValid),
  );

  // ---- Adding and removing lines ----------------------------------------

  const lineKey = (kind: LineKind, id: number) => `${kind}:${id}`;

  // Value of the "add" picker: "<kind>:<id>", or "".
  let newLine = $state("");
  let newLineQuantity = $state<number | null>(1);
  const newLineKind = $derived(
    newLine ? (newLine.split(":")[0] as LineKind) : null,
  );
  const canAdd = $derived(!!newLineKind && quantityValid(newLineQuantity));

  // An item, labour or assembly already on the order can't be added twice.
  const onOrder = $derived(
    new Set(draft?.lines.map((l) => lineKey(l.kind, l.id)) ?? []),
  );

  const options = $derived<Record<LineKind, (Item | Labour | Assembly)[]>>({
    item: items,
    labour: labours,
    assembly: assemblies,
  });

  const lineOptions = $derived<SelectOption[]>(
    KINDS.flatMap((kind) =>
      options[kind].map((o) => {
        const key = lineKey(kind, o.id);
        return {
          value: key,
          label: o.name,
          hint: o.sku ?? undefined,
          group: GROUP_LABEL[kind],
          disabled: onOrder.has(key),
        };
      }),
    ),
  );

  function addLine() {
    if (!draft || !newLineKind || !canAdd) return;
    const kind = newLineKind;
    const id = Number(newLine.split(":")[1]);
    const source = options[kind].find((o) => o.id === id);
    if (!source || onOrder.has(newLine)) return;

    draft.lines.push({
      kind,
      id,
      name: source.name,
      sku: source.sku,
      quantity: newLineQuantity,
    });
    newLine = "";
    newLineQuantity = 1;
  }

  function removeLine(index: number) {
    draft?.lines.splice(index, 1);
  }

  // ---- Saving -------------------------------------------------------------

  // Save with status Fini waits for "Mark as Fini?" to be confirmed.
  let confirmingFini = $state(false);

  async function create() {
    if (!draft || !valid) return;
    saving = true;
    saveError = null;
    try {
      const result = await invoke<ServiceOrderSaveResult>(
        "create_complete_service_order",
        { order: toInput(0, draft) },
      );
      soNotice.warnings = result.warnings;
      await goto("/ServiceOrder");
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function update() {
    if (!order || !draft || !dirty || !valid || locked) return;
    saving = true;
    saveError = null;
    try {
      const result = await invoke<ServiceOrderSaveResult>(
        "update_complete_service_order",
        { order: toInput(order.id, draft) },
      );
      soNotice.warnings = result.warnings;
      await goto("/ServiceOrder");
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  function save() {
    if (saving) return;
    if (isNew) create();
    else if (draft?.statusId === STATUS_FINISHED && dirty && valid)
      confirmingFini = true;
    else update();
  }

  // New: back to the list. Existing: drop the changes.
  function cancel() {
    if (isNew) {
      goto("/ServiceOrder");
    } else if (complete) {
      draft = toDraft(complete);
      resetDates();
    }
  }
</script>

<section class="so-screen">
  <div class="so-detail">
    {#if loading && !complete}
      <PageHeader
        backHref="/ServiceOrder"
        backLabel="Back to service orders"
        showTitle={false}
      />
      <p class="empty-state">Loading…</p>
    {:else if error}
      <PageHeader
        backHref="/ServiceOrder"
        backLabel="Back to service orders"
        showTitle={false}
      />
      <Banner tone="error">{error}</Banner>
    {:else if complete && order && draft}
      <PageHeader
        backHref="/ServiceOrder"
        backLabel="Back to service orders"
        title={isNew ? "New service order" : `Service order #${order.id}`}
      >
        {#snippet status()}
          {#if !isNew && savedStatus}
            <span class="status-pill {variant ? `status-pill-${variant}` : ''}">
              {savedStatus}
            </span>
          {/if}
        {/snippet}
        {#snippet actions()}
          {#if !locked}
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
              form="so-form"
              class="btn btn-success"
              disabled={saving || !valid || (!isNew && !dirty)}
            >
              {saving ? "Saving…" : isNew ? "Create" : "Save"}
            </button>
          {/if}
        {/snippet}
      </PageHeader>

      {#if locked}
        <Banner tone="info">
          This service order is finished and can no longer be changed.
        </Banner>
      {/if}
      {#if saveError}
        <Banner tone="error">{saveError}</Banner>
      {/if}

      <form
        id="so-form"
        onsubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <!-- A disabled fieldset makes every input in it read-only at once. -->
        <fieldset disabled={locked}>
          <div class="card card-pad-md">
            <dl>
              <dt><label class="input-label" for="so-status">Status</label></dt>
              <dd>
                <Select
                  id="so-status"
                  options={statusOptions}
                  value={draft.statusId}
                  disabled={locked}
                  onchange={(v) => {
                    if (draft) draft.statusId = Number(v);
                  }}
                />
              </dd>

              <dt>
                <label class="input-label" for="so-date-created">
                  Creation date
                </label>
              </dt>
              <dd>
                <span class="date-field">
                  <input
                    id="so-date-created"
                    class="form-input"
                    aria-invalid={draft.dateCreated.trim() === "" ||
                      badDates.dateCreated}
                    type="date"
                    max={MAX_DATE}
                    bind:value={draft.dateCreated}
                    oninput={checkDate("dateCreated")}
                    onchange={checkDate("dateCreated")}
                    onblur={checkDate("dateCreated")}
                    required
                  />
                  <span class="date-field__icon">
                    <Icon name="calendar" size="sm" />
                  </span>
                </span>
              </dd>

              <dt>
                <label class="input-label" for="so-date-due">Due date</label>
              </dt>
              <dd>
                <span class="date-field">
                  <input
                    id="so-date-due"
                    class="form-input"
                    aria-invalid={badDates.dateDue}
                    type="date"
                    max={MAX_DATE}
                    bind:value={draft.dateDue}
                    oninput={checkDate("dateDue")}
                    onchange={checkDate("dateDue")}
                    onblur={checkDate("dateDue")}
                  />
                  <span class="date-field__icon">
                    <Icon name="calendar" size="sm" />
                  </span>
                </span>
              </dd>

              <dt>
                <label class="input-label" for="so-employee">Employee</label>
              </dt>
              <dd>
                <Select
                  id="so-employee"
                  options={employeeOptions}
                  value={draft.employeeId}
                  disabled={locked}
                  onchange={(v) => {
                    if (draft) draft.employeeId = v === null ? null : Number(v);
                  }}
                />
              </dd>

              <dt>
                <label class="input-label" for="so-customer">Customer</label>
              </dt>
              <dd>
                <Select
                  id="so-customer"
                  options={customerOptions}
                  value={draft.customerId}
                  disabled={locked}
                  onchange={(v) => {
                    if (draft) draft.customerId = v === null ? null : Number(v);
                  }}
                />
              </dd>
            </dl>
          </div>

          <!-- Contents table has its own card look; add line sits on top, so
               large orders need no scrolling to add a line. -->
          <div class="data-table-container so-lines">
            <h2 class="card-title so-lines__title">Contents</h2>
            <table class="data-table">
              <thead>
                <tr>
                  <th class="so-lines__type">Type</th>
                  <th>Name</th>
                  <th class="so-lines__sku">SKU</th>
                  <th class="so-lines__qty">Qty</th>
                  {#if !locked}<th class="so-lines__action"></th>{/if}
                </tr>
              </thead>
              <tbody>
                {#if !locked}
                  <tr>
                    <td colspan="3">
                      <Select
                        ariaLabel="Item, labour or assembly to add"
                        placeholder="Add an item, labour or assembly…"
                        options={lineOptions}
                        value={newLine || null}
                        onchange={(v) => (newLine = v === null ? "" : String(v))}
                      />
                    </td>
                    <td class="so-lines__qty">
                      <input
                        class="form-input so-lines__qty-input"
                        type="number"
                        min="1"
                        step="1"
                        aria-label="Quantity to add"
                        aria-invalid={!quantityValid(newLineQuantity)}
                        bind:value={newLineQuantity}
                        onkeydown={(e) => {
                          // Enter adds the line instead of submitting the form.
                          if (e.key === "Enter") {
                            e.preventDefault();
                            addLine();
                          }
                        }}
                      />
                    </td>
                    <td class="so-lines__action">
                      <button
                        type="button"
                        class="btn btn-secondary btn-sm"
                        disabled={!canAdd}
                        onclick={addLine}
                      >
                        Add
                      </button>
                    </td>
                  </tr>
                {/if}
                {#each draft.lines as line, index (lineKey(line.kind, line.id))}
                  <tr>
                    <td class="cell-sub-text">{KIND_LABEL[line.kind]}</td>
                    <td><span class="cell-primary-text">{line.name}</span></td>
                    <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
                    <td class="so-lines__qty">
                      {#if locked}
                        {line.quantity}
                      {:else}
                        <input
                          class="form-input so-lines__qty-input"
                          aria-invalid={!quantityValid(line.quantity)}
                          type="number"
                          min="1"
                          step="1"
                          aria-label="Quantity of {line.name}"
                          bind:value={draft.lines[index].quantity}
                        />
                      {/if}
                    </td>
                    {#if !locked}
                      <td class="so-lines__action">
                        <button
                          type="button"
                          class="icon-btn icon-btn-ghost icon-btn-xs"
                          aria-label="Remove {line.name}"
                          title="Remove"
                          onclick={() => removeLine(index)}
                        >
                          <Icon name="close" size="xs" />
                        </button>
                      </td>
                    {/if}
                  </tr>
                {:else}
                  <tr>
                    <td colspan={locked ? 4 : 5}>
                      <p class="empty-state">Nothing on this order yet.</p>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>

          <div class="card card-pad-md">
            <dl>
              <dt>
                <label class="input-label" for="so-notes-internal">
                  Internal notes
                </label>
              </dt>
              <dd>
                <input
                  id="so-notes-internal"
                  class="form-input"
                  placeholder="Only internal"
                  bind:value={draft.notesInternal}
                />
              </dd>

              <dt>
                <label class="input-label" for="so-notes-receipt">
                  Receipt notes
                </label>
              </dt>
              <dd>
                <input
                  id="so-notes-receipt"
                  class="form-input"
                  placeholder="Appears on receipts"
                  bind:value={draft.notesReceipt}
                />
              </dd>
            </dl>
          </div>
        </fieldset>
      </form>
    {/if}
  </div>
</section>

{#if confirmingFini}
  <Dialog
    title="Mark this service order as Fini?"
    tone="danger"
    confirmLabel="Mark as Fini"
    busy={saving}
    onconfirm={() => {
      confirmingFini = false;
      update();
    }}
    oncancel={() => (confirmingFini = false)}
  >
    <p>It can't be changed afterwards.</p>
  </Dialog>
{/if}

<style>
  /* Own scroll container, as on the list pages */
  .so-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-y: auto;
    box-sizing: border-box;
    background: var(--bg-page);
  }
  .so-detail {
    box-sizing: border-box;
    width: 100%;
    max-width: var(--layout-detail-max-width);
    margin: 0 auto;
    padding: var(--layout-page-padding) var(--layout-page-gutter);
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }
  /* The fieldset only groups the inputs; it has no look of its own. */
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    border: 0;
    padding: 0;
    margin: 0;
    min-width: 0;
  }

  /* Form grid, inline layout: label column, then field */
  dl {
    display: grid;
    grid-template-columns: var(--field-inline-label-width) 1fr;
    align-items: center;
    gap: var(--space-12) var(--space-24);
    margin: 0;
  }
  dt,
  dd {
    margin: 0;
    min-width: 0;
  }
  dd {
    overflow-wrap: anywhere;
  }
  dd > .form-input {
    width: 100%;
  }

  /* Date field: calendar icon in place of native picker icon. Native icon
     stays clickable under it, so a click still opens the picker. */
  .date-field {
    position: relative;
    display: block;
  }
  .date-field .form-input {
    width: 100%;
  }
  .date-field input::-webkit-calendar-picker-indicator {
    opacity: 0;
    cursor: pointer;
  }
  .date-field__icon {
    position: absolute;
    top: 50%;
    right: var(--space-12);
    display: flex;
    color: var(--text-muted);
    transform: translateY(-50%);
    pointer-events: none;
  }

  /* Contents table. Visible overflow lets the picker list open past the
     table edge. */
  .so-lines {
    overflow: visible;
  }
  .so-lines__title {
    margin: 0;
    padding: var(--space-12) var(--space-16);
  }
  .so-lines__type {
    width: var(--table-col-type-width);
  }
  .so-lines__sku {
    width: var(--table-col-sku-width);
  }
  .so-lines__qty {
    width: var(--table-col-narrow-width);
    text-align: right;
  }
  .so-lines__action {
    width: var(--table-col-narrow-width);
    text-align: right;
  }
  /* Number field sm */
  .so-lines__qty-input {
    width: var(--field-qty-width);
    height: var(--control-height-sm);
    text-align: right;
  }
</style>
