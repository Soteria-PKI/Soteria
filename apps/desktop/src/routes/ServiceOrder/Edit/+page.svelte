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
  // display. Labour has no quantity, so its `quantity` is always null.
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
  const hasQuantity = (kind: LineKind) => kind !== "labour";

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
    ...c.labours.map(({ labour }) => ({
      kind: "labour" as const,
      id: labour.id,
      name: labour.name,
      sku: labour.sku,
      quantity: null,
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
    const linesOf = (kind: "item" | "assembly") =>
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
      labours: d.lines.filter((l) => l.kind === "labour").map((l) => l.id),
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
  let savedMessage = $state<string | null>(null);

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
      savedMessage = null;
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

  const quantityValid = (q: number | null) =>
    q !== null && Number.isInteger(q) && q >= 1;
  const lineValid = (l: Line) => !hasQuantity(l.kind) || quantityValid(l.quantity);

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

  // An invalid date counts as a change, so Save/Discard stay visible (Save
  // disabled) instead of vanishing because the field reads as "".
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

  // Value of the "add" dropdown: "<kind>:<id>", or "".
  let newLine = $state("");
  let newLineQuantity = $state<number | null>(1);
  const newLineKind = $derived(
    newLine ? (newLine.split(":")[0] as LineKind) : null,
  );
  const canAdd = $derived(
    !!newLineKind &&
      (!hasQuantity(newLineKind) || quantityValid(newLineQuantity)),
  );

  // An item, labour or assembly already on the order can't be added twice.
  const onOrder = $derived(
    new Set(draft?.lines.map((l) => lineKey(l.kind, l.id)) ?? []),
  );

  const options = $derived<Record<LineKind, (Item | Labour | Assembly)[]>>({
    item: items,
    labour: labours,
    assembly: assemblies,
  });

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
      quantity: hasQuantity(kind) ? newLineQuantity : null,
    });
    newLine = "";
    newLineQuantity = 1;
  }

  function removeLine(index: number) {
    draft?.lines.splice(index, 1);
  }

  // ---- Saving -------------------------------------------------------------

  async function create(addAnother: boolean) {
    if (!draft || !valid) return;
    saving = true;
    saveError = null;
    savedMessage = null;
    try {
      const result = await invoke<ServiceOrderSaveResult>(
        "create_complete_service_order",
        { order: toInput(0, draft) },
      );
      if (addAnother) {
        initNew();
        savedMessage = result.warnings.length
          ? `Service order created. Low stock: ${result.warnings.join(", ")}`
          : "Service order created. Ready for the next one.";
      } else {
        soNotice.warnings = result.warnings;
        await goto("/ServiceOrder");
      }
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function save() {
    if (isNew) return create(false);
    if (!order || !draft || !dirty || !valid || locked) return;
    if (
      draft.statusId === STATUS_FINISHED &&
      !confirm("Mark this service order as Fini? It can't be changed afterwards.")
    )
      return;
    saving = true;
    saveError = null;
    savedMessage = null;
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
</script>

<section class="so-screen">
  <div class="table-toolbar">
    <a class="btn btn-primary" href="/ServiceOrder">← Return to service orders</a>
  </div>

  <div class="so-detail">
    {#if loading && !complete}
      <p class="cell-sub-text">Loading…</p>
    {:else if error}
      <p class="cell-sub-text">{error}</p>
    {:else if complete && order && draft}
      <header class="so-detail__header">
        <h1>{isNew ? "New service order" : `Service order #${order.id}`}</h1>
        {#if !isNew && savedStatus}
          <span class="status-pill {variant ? `status-pill-${variant}` : ''}">
            {savedStatus}
          </span>
        {/if}
      </header>

      {#if locked}
        <p class="cell-sub-text">
          This service order is finished and can no longer be changed.
        </p>
      {/if}

      <form
        onsubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <!-- A disabled fieldset makes every input in it read-only at once. -->
        <fieldset disabled={locked}>
          <div class="data-table-container so-detail__card">
            <dl>
              <dt class="input-label">Status</dt>
              <dd>
                <select class="form-input" bind:value={draft.statusId}>
                  {#each statuses as s (s.id)}
                    <option value={s.id}>{s.name}</option>
                  {/each}
                </select>
              </dd>

              <dt class="input-label">Creation date</dt>
              <dd>
                <input
                  class="form-input"
                  class:field-missing={draft.dateCreated.trim() === "" ||
                    badDates.dateCreated}
                  type="date"
                  max={MAX_DATE}
                  bind:value={draft.dateCreated}
                  oninput={checkDate("dateCreated")}
                  onchange={checkDate("dateCreated")}
                  onblur={checkDate("dateCreated")}
                  required
                />
              </dd>

              <dt class="input-label">Due date</dt>
              <dd>
                <input
                  class="form-input"
                  class:field-missing={badDates.dateDue}
                  type="date"
                  max={MAX_DATE}
                  bind:value={draft.dateDue}
                  oninput={checkDate("dateDue")}
                  onchange={checkDate("dateDue")}
                  onblur={checkDate("dateDue")}
                />
              </dd>

              <dt class="input-label">Employee</dt>
              <dd>
                <select class="form-input" bind:value={draft.employeeId}>
                  <option value={null}>—</option>
                  {#each employees as e (e.id)}
                    <option value={e.id}>{e.name} ({e.employeeNumber})</option>
                  {/each}
                </select>
              </dd>

              <dt class="input-label">Customer</dt>
              <dd>
                <select class="form-input" bind:value={draft.customerId}>
                  <option value={null}>—</option>
                  {#each customers as c (c.id)}
                    <option value={c.id}>{c.name}</option>
                  {/each}
                </select>
              </dd>
            </dl>

            <div class="so-lines">
              <h2 class="input-label so-lines__title">Contents</h2>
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
                  {#each draft.lines as line, index (lineKey(line.kind, line.id))}
                    <tr>
                      <td class="cell-sub-text">{KIND_LABEL[line.kind]}</td>
                      <td><span class="cell-primary-text">{line.name}</span></td>
                      <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
                      <td class="so-lines__qty">
                        {#if !hasQuantity(line.kind)}
                          <span class="cell-sub-text">—</span>
                        {:else if locked}
                          {line.quantity}
                        {:else}
                          <input
                            class="form-input so-lines__qty-input"
                            class:field-missing={!quantityValid(line.quantity)}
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
                            class="btn btn-secondary btn-sm"
                            onclick={() => removeLine(index)}
                          >
                            Remove
                          </button>
                        </td>
                      {/if}
                    </tr>
                  {:else}
                    <tr>
                      <td colspan={locked ? 4 : 5} class="cell-sub-text">
                        Nothing on this order yet.
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>

              {#if !locked}
                <div class="so-lines__add">
                  <select
                    class="form-input"
                    aria-label="Item, labour or assembly to add"
                    bind:value={newLine}
                  >
                    <option value="">Add an item, labour or assembly…</option>
                    {#each ["item", "labour", "assembly"] as const as kind}
                      <optgroup label={GROUP_LABEL[kind]}>
                        {#each options[kind] as o (o.id)}
                          {@const key = lineKey(kind, o.id)}
                          <option value={key} disabled={onOrder.has(key)}>
                            {o.name}{o.sku ? ` (${o.sku})` : ""}
                          </option>
                        {/each}
                      </optgroup>
                    {/each}
                  </select>
                  {#if newLineKind === null || hasQuantity(newLineKind)}
                    <input
                      class="form-input so-lines__qty-input"
                      type="number"
                      min="1"
                      step="1"
                      aria-label="Quantity to add"
                      bind:value={newLineQuantity}
                      onkeydown={(e) => {
                        // Enter adds the line instead of submitting the form.
                        if (e.key === "Enter") {
                          e.preventDefault();
                          addLine();
                        }
                      }}
                    />
                  {/if}
                  <button
                    type="button"
                    class="btn btn-secondary"
                    disabled={!canAdd}
                    onclick={addLine}
                  >
                    Add
                  </button>
                </div>
              {/if}
            </div>
          </div>

          <div class="data-table-container so-detail__card">
            <dl>
              <dt class="input-label">Internal notes</dt>
              <dd>
                <input
                  class="form-input"
                  placeholder="Only internal"
                  bind:value={draft.notesInternal}
                />
              </dd>

              <dt class="input-label">Receipt notes</dt>
              <dd>
                <input
                  class="form-input"
                  placeholder="Appears on receipts"
                  bind:value={draft.notesReceipt}
                />
              </dd>
            </dl>
          </div>
        </fieldset>

        {#if !locked && (saveError || savedMessage || (isNew ? valid : dirty))}
          <div class="so-detail__actions">
            {#if saveError}
              <span class="cell-sub-text">{saveError}</span>
            {:else if savedMessage}
              <span class="cell-sub-text">{savedMessage}</span>
            {/if}
            {#if isNew}
              {#if valid}
                <button
                  type="button"
                  class="btn btn-secondary"
                  disabled={saving}
                  onclick={() => create(true)}
                >
                  Save & add another
                </button>
                <button type="submit" class="btn btn-primary" disabled={saving}>
                  {saving ? "Saving…" : "Create service order"}
                </button>
              {/if}
            {:else if dirty}
              <button
                type="button"
                class="btn btn-secondary"
                disabled={saving}
                onclick={() => {
                  draft = toDraft(complete!);
                  resetDates();
                }}
              >
                Discard
              </button>
              <button
                type="submit"
                class="btn btn-primary"
                disabled={saving || !valid}
              >
                {saving ? "Saving…" : "Save"}
              </button>
            {/if}
          </div>
        {/if}
      </form>
    {/if}
  </div>
</section>

<style>
  /* Same screen and card layout as the purchase order detail page */
  .so-screen {
    width: 100%;
    min-height: 100vh;
    box-sizing: border-box;
    background: var(--surface-subtle, #f1f5f9);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }
  .so-detail {
    box-sizing: border-box;
    width: 100%;
    max-width: 720px;
    margin: 0 auto;
    padding: 24px 16px;
  }
  .so-detail__header {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .so-detail__card {
    padding: 8px 16px;
    margin-bottom: 16px;
  }
  .so-detail__actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    padding: 0 0 8px;
  }
  /* The fieldset only groups the inputs; it has no look of its own. */
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
    min-width: 0;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    align-items: center;
    gap: 12px 24px;
    margin: 0;
  }
  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  dd :global(.form-input) {
    width: 100%;
  }

  /* Item, labour and assembly lines (same as the purchase order lines) */
  .so-lines {
    margin-top: 20px;
  }
  .so-lines__title {
    margin: 0 0 8px;
  }
  .so-lines :global(.data-table) {
    width: 100%;
  }
  .so-lines__type {
    width: 72px;
  }
  .so-lines__sku {
    width: 120px;
  }
  .so-lines__qty {
    width: 88px;
    text-align: right;
  }
  .so-lines__action {
    width: 84px;
    text-align: right;
  }
  .so-lines__qty-input {
    width: 72px;
    box-sizing: border-box;
    text-align: right;
  }
  .so-lines__add {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 12px 0 4px;
  }
  .so-lines__add select {
    flex: 1 1 auto;
    min-width: 0;
  }

  /* Mandatory field still empty, an invalid date, or a quantity below 1 */
  .field-missing,
  .field-missing:focus {
    border-color: #dc2626;
    background-color: #fef2f2;
    box-shadow: 0 0 0 2px #fee2e2;
  }
</style>
