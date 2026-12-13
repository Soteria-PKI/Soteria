<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import Combobox, { type ComboOption } from "$lib/components/Combobox.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import PublishDialog from "$lib/components/PublishDialog.svelte";
  import {
    type EditLine,
    finalPrice,
    formatDuration,
    formatMoney,
    type LineKind,
    lineTotal,
    SERVICE_STATUS,
    toEditLines,
    totals,
  } from "$lib/services";
  import type { Assembly } from "$lib/types/Assembly";
  import type { Category } from "$lib/types/Category";
  import type { CompleteService } from "$lib/types/CompleteService";
  import type { CompleteServiceInput } from "$lib/types/CompleteServiceInput";
  import type { Employee } from "$lib/types/Employee";
  import type { Item } from "$lib/types/Item";
  import type { Labour } from "$lib/types/Labour";

  // Editable copy of a working copy. Internal notes are apart: they save alone.
  type Draft = {
    name: string;
    description: string;
    categoryId: number | null;
    employeeId: number | null;
    /** Text of manual price field; empty means "use calculated price". */
    priceText: string;
    lines: EditLine[];
  };

  const KIND_LABEL: Record<LineKind, string> = {
    labour: "Labour",
    item: "Item",
    assembly: "Assembly",
  };
  const KIND_ORDER: LineKind[] = ["labour", "item", "assembly"];

  let complete = $state<CompleteService | null>(null);
  let draft = $state<Draft | null>(null);
  let mode = $state<"view" | "edit">("view");
  let loading = $state(true);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let dialog = $state<"publish" | "delete" | null>(null);

  let notes = $state("");
  let notesState = $state<"idle" | "saved">("idle");

  let categories = $state<Category[]>([]);
  let employees = $state<Employee[]>([]);
  let labours = $state<Labour[]>([]);
  let items = $state<Item[]>([]);
  let assemblies = $state<Assembly[]>([]);

  // "<kind>:<id>" picked in add row, and quantity to add.
  let newLine = $state<string | null>(null);
  let newQuantity = $state<number | null>(1);
  let typingPrice = $state(false);

  const isNew = $derived(page.params.id === "new");
  const status = $derived(complete?.service.statusId ?? SERVICE_STATUS.draft);
  const hasHistory = $derived((complete?.currentVersion ?? null) !== null);

  const emptyDraft = (): Draft => ({
    name: "",
    description: "",
    categoryId: null,
    employeeId: null,
    priceText: "",
    lines: [],
  });

  const toDraft = (c: CompleteService): Draft => ({
    name: c.service.name,
    description: c.service.description ?? "",
    categoryId: c.service.categoryId,
    employeeId: c.service.employeeId,
    priceText: c.service.price === null ? "" : c.service.price.toFixed(2),
    lines: toEditLines(c),
  });

  async function load(id: string) {
    loading = true;
    error = null;
    try {
      [categories, employees, labours, items, assemblies] = await Promise.all([
        invoke<Category[]>("read_category"),
        invoke<Employee[]>("read_employee"),
        invoke<Labour[]>("read_labour"),
        invoke<Item[]>("read_item"),
        invoke<Assembly[]>("read_assembly"),
      ]);
      if (id === "new") {
        complete = null;
        draft = emptyDraft();
        notes = "";
        mode = "edit";
      } else {
        const found = await invoke<CompleteService | null>(
          "read_one_complete_service",
          { id: Number(id) },
        );
        if (!found) throw new Error(`Service ${id} not found`);
        complete = found;
        draft = toDraft(found);
        notes = found.service.notesInternal ?? "";
        // A draft opens in edit mode; published and archived in view mode.
        mode =
          found.service.statusId === SERVICE_STATUS.draft ? "edit" : "view";
      }
      notesState = "idle";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  // Runs again only when route id changes: load reads no state before its
  // first await, so effect tracks route id only.
  $effect(() => {
    load(page.params.id ?? "");
  });

  /** Manual price from its text: null when empty, NaN when not a price. */
  function parsePrice(text: string): number | null {
    const t = text.trim();
    if (t === "") return null;
    return /^\d+(\.\d{1,2})?$/.test(t) ? Number(t) : Number.NaN;
  }

  const manualPrice = $derived(parsePrice(draft?.priceText ?? ""));
  const priceValid = $derived(!Number.isNaN(manualPrice));
  const sums = $derived(totals(draft?.lines ?? []));
  const newPrice = $derived(
    finalPrice(priceValid ? manualPrice : null, sums.calculated),
  );
  const countOf = (kind: LineKind) =>
    draft?.lines.filter((l) => l.kind === kind).length ?? 0;

  const quantityValid = (q: number | null) =>
    q !== null && Number.isInteger(q) && q >= 1;
  const canSave = $derived(
    !!draft &&
      draft.name.trim() !== "" &&
      draft.lines.every((l) => quantityValid(l.quantity)) &&
      priceValid,
  );
  const canPublish = $derived(canSave && countOf("labour") > 0);
  // Edits not saved yet (notes save alone, so they do not count).
  const dirty = $derived(
    !!complete &&
      !!draft &&
      JSON.stringify(draft) !== JSON.stringify(toDraft(complete)),
  );
  const publishHint = $derived(
    canPublish
      ? undefined
      : "A service needs a name and at least 1 labour line to publish",
  );

  // "Not published yet", or "v3 published 2026-11-02".
  const subtitle = $derived(
    !complete || complete.currentVersion === null
      ? "Not published yet"
      : `v${complete.currentVersion} published ${complete.currentPublishedOn ?? ""}`,
  );

  const lineKey = (l: { kind: LineKind; id: number }) => `${l.kind}:${l.id}`;
  const onService = $derived(new Set(draft?.lines.map(lineKey) ?? []));

  const categoryOptions = $derived<ComboOption[]>([
    { value: null, label: "None" },
    ...categories.map((c) => ({ value: c.id, label: c.name })),
  ]);
  const employeeOptions = $derived<ComboOption[]>([
    { value: null, label: "None" },
    ...employees.map((e) => ({ value: e.id, label: e.name })),
  ]);
  const lineOptions = $derived.by(() => {
    const option = (
      kind: LineKind,
      group: string,
      target: { id: number; name: string; sku: string | null },
    ): ComboOption => ({
      value: `${kind}:${target.id}`,
      label: target.name,
      hint: target.sku ?? undefined,
      group,
      disabled: onService.has(`${kind}:${target.id}`),
      disabledHint: "on service",
    });
    return [
      ...labours.map((l) => option("labour", "Labour", l)),
      ...items.map((i) => option("item", "Items", i)),
      ...assemblies.map((a) => option("assembly", "Assemblies", a)),
    ];
  });
  const categoryName = (id: number | null) =>
    categories.find((c) => c.id === id)?.name ?? "—";
  const employeeName = (id: number | null) =>
    employees.find((e) => e.id === id)?.name ?? "None";

  function addLine() {
    if (!draft || !newLine || !quantityValid(newQuantity)) return;
    const [kind, rawId] = newLine.split(":") as [LineKind, string];
    const id = Number(rawId);
    const source =
      kind === "labour"
        ? labours.find((l) => l.id === id)
        : kind === "item"
          ? items.find((i) => i.id === id)
          : assemblies.find((a) => a.id === id);
    if (!source || onService.has(newLine)) return;
    draft.lines.push({
      kind,
      id,
      name: source.name,
      sku: source.sku,
      unitPrice: source.price ?? 0,
      duration: kind === "labour" ? ((source as Labour).duration ?? 0) : 0,
      quantity: newQuantity,
    });
    // Keep table order: labour, items, assemblies.
    draft.lines.sort(
      (a, b) => KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind),
    );
    newLine = null;
    newQuantity = 1;
  }

  const removeLine = (line: EditLine) => {
    if (draft) draft.lines = draft.lines.filter((l) => l !== line);
  };

  const toInput = (d: Draft): CompleteServiceInput => {
    const linesOf = (kind: LineKind) =>
      d.lines
        .filter((l) => l.kind === kind)
        .map((l) => ({ id: l.id, quantity: l.quantity ?? 0 }));
    return {
      service: {
        id: complete?.service.id ?? 0,
        name: d.name.trim(),
        description: d.description.trim() || null,
        categoryId: d.categoryId,
        employeeId: d.employeeId,
        statusId: status,
        price: manualPrice,
        notesInternal: notes.trim() || null,
        versionOf: null,
        versionNumber: null,
        publishedOn: null,
      },
      labours: linesOf("labour"),
      items: linesOf("item"),
      assemblies: linesOf("assembly"),
    };
  };

  /** Saves notes alone when they change (existing service only). */
  async function saveNotes() {
    if (!complete) return;
    const text = notes.trim();
    if (text === (complete.service.notesInternal ?? "")) return;
    try {
      await invoke("update_service_notes", {
        id: complete.service.id,
        notes: text || null,
      });
      complete.service.notesInternal = text || null;
      notesState = "saved";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Saves working copy. Returns its id (new or existing). */
  async function save(): Promise<number> {
    if (!draft) throw new Error("Nothing to save");
    if (isNew) {
      return invoke<number>("create_complete_service", {
        service: toInput(draft),
      });
    }
    await invoke("update_complete_service", { service: toInput(draft) });
    return complete!.service.id;
  }

  async function run(work: () => Promise<void>) {
    busy = true;
    error = null;
    try {
      await work();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      // Close dialog, so error shows on page and not behind scrim.
      dialog = null;
    } finally {
      busy = false;
    }
  }

  const reopen = async (id: number) => {
    if (isNew) await goto(`/services/${id}`, { replaceState: true });
    else await load(String(id));
  };

  const onSave = () => run(async () => reopen(await save()));

  // A new service first moves to its own page, so a failed publish does not
  // leave page on /services/new, where a retry makes a second draft.
  const onPublish = () =>
    run(async () => {
      const id = await save();
      if (isNew) await goto(`/services/${id}`, { replaceState: true });
      await invoke("publish_service", { id });
      dialog = null;
      await load(String(id));
    });

  const onArchive = () =>
    run(async () => {
      await invoke("archive_service", { id: complete!.service.id });
      await load(String(complete!.service.id));
    });

  const onRestore = () =>
    run(async () => {
      await invoke("restore_service", { id: complete!.service.id });
      await load(String(complete!.service.id));
    });

  const onDelete = () =>
    run(async () => {
      await invoke("delete_draft_service", { id: complete!.service.id });
      dialog = null;
      await goto("/services");
    });

  function onCancel() {
    if (isNew) {
      goto("/services");
    } else if (complete) {
      draft = toDraft(complete);
      mode = "view";
    }
  }
</script>

<section class="service-screen">
  <a class="service-back" href="/services">← Return to services</a>

  {#if loading}
    <p class="cell-sub-text">Loading…</p>
  {:else if !draft}
    <p class="service-error" role="alert">{error ?? "Service not found."}</p>
  {:else}
    <header class="service-header">
      <div class="service-title">
        <div class="service-title-line">
          <h1>{draft.name.trim() || "New service"}</h1>
          {#if status === SERVICE_STATUS.draft}
            <span class="status-pill status-pill-neutral">Draft</span>
          {:else if status === SERVICE_STATUS.archived}
            <span class="status-pill status-pill-dark">Archived</span>
          {:else if complete?.hasUnpublishedChanges}
            <span class="service-changes">Unpublished changes</span>
          {:else}
            <span class="status-pill status-pill-completed">Published</span>
          {/if}
        </div>
        <p class="service-subtitle">{subtitle}</p>
      </div>

      <div class="service-actions">
        {#if mode === "view"}
          {#if status === SERVICE_STATUS.archived}
            <button
              type="button"
              class="btn btn-primary"
              disabled={busy}
              onclick={onRestore}>Restore</button
            >
          {:else}
            <button
              type="button"
              class="btn btn-secondary"
              disabled={busy}
              onclick={onArchive}>Archive</button
            >
            <button
              type="button"
              class="btn btn-primary"
              disabled={busy}
              onclick={() => (mode = "edit")}>Edit</button
            >
          {/if}
        {:else}
          {#if status === SERVICE_STATUS.published || isNew}
            <button
              type="button"
              class="btn btn-danger"
              disabled={busy}
              onclick={onCancel}>Cancel</button
            >
          {:else if hasHistory}
            <button
              type="button"
              class="btn btn-secondary"
              disabled={busy || dirty}
              title={dirty
                ? "Save your changes before you archive this service"
                : undefined}
              onclick={onArchive}>Archive</button
            >
          {:else}
            <button
              type="button"
              class="btn btn-danger-outline"
              disabled={busy}
              onclick={() => (dialog = "delete")}>Delete</button
            >
          {/if}
          <button
            type="button"
            class="btn btn-success"
            disabled={busy || !canSave}
            onclick={onSave}>Save</button
          >
          <button
            type="button"
            class="btn btn-primary"
            disabled={busy || !canPublish}
            title={publishHint}
            onclick={() => (dialog = "publish")}>Publish</button
          >
        {/if}
      </div>
    </header>

    {#if error}
      <p class="service-error" role="alert">{error}</p>
    {/if}

    <div class="service-body">
      <div class="service-main">
        <div class="service-card service-details">
          <div class="details-row">
            <div class="field field-name">
              <span class="input-label">Name</span>
              {#if mode === "edit"}
                <input
                  class="form-input"
                  aria-label="Name"
                  bind:value={draft.name}
                />
              {:else}
                <span class="field-value">{draft.name}</span>
              {/if}
            </div>
            <div class="field field-category">
              <span class="input-label">Category</span>
              {#if mode === "edit"}
                <Combobox
                  ariaLabel="Category"
                  options={categoryOptions}
                  bind:value={draft.categoryId}
                />
              {:else}
                <span class="field-value">{categoryName(draft.categoryId)}</span
                >
              {/if}
            </div>
            <div class="field field-employee">
              <span class="input-label"
                >{mode === "edit" ? "Employee (optional)" : "Employee"}</span
              >
              {#if mode === "edit"}
                <Combobox
                  ariaLabel="Employee"
                  options={employeeOptions}
                  bind:value={draft.employeeId}
                />
              {:else}
                <span class="field-value">{employeeName(draft.employeeId)}</span
                >
              {/if}
            </div>
          </div>
          <div class="details-row">
            <div class="field field-text">
              <span class="input-label">Description</span>
              {#if mode === "edit"}
                <textarea
                  class="form-input field-area"
                  aria-label="Description"
                  bind:value={draft.description}></textarea>
              {:else}
                <span class="field-value">{draft.description || "—"}</span>
              {/if}
            </div>
            <div class="field field-text">
              <div class="field-label-row">
                <span class="input-label">Internal notes</span>
                {#if notesState === "saved"}
                  <span class="notes-saved">Saved</span>
                {/if}
              </div>
              <textarea
                class="form-input field-area"
                aria-label="Internal notes"
                bind:value={notes}
                oninput={() => (notesState = "idle")}
                onblur={saveNotes}></textarea>
            </div>
          </div>
        </div>

        <div class="service-card service-contents">
          <h2 class="input-label contents-title">Contents</h2>
          <table class="data-table contents-table">
            <thead>
              <tr>
                <th class="c-type">Type</th>
                <th class="c-name">Name</th>
                <th class="c-sku">SKU</th>
                <th class="c-qty">Qty</th>
                <th class="c-unit">Unit price</th>
                <th class="c-total">Total</th>
                {#if mode === "edit"}<th class="c-action"></th>{/if}
              </tr>
            </thead>
            <tbody>
              {#each draft.lines as line (lineKey(line))}
                <tr>
                  <td class="cell-sub-text">{KIND_LABEL[line.kind]}</td>
                  <td><span class="cell-primary-text">{line.name}</span></td>
                  <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
                  <td>
                    {#if mode === "edit"}
                      <input
                        class={[
                          "form-input qty-input",
                          { invalid: !quantityValid(line.quantity) },
                        ]}
                        type="number"
                        min="1"
                        step="1"
                        aria-label="Quantity of {line.name}"
                        bind:value={line.quantity}
                      />
                    {:else}
                      {line.quantity}
                    {/if}
                  </td>
                  <td>{formatMoney(line.unitPrice)}</td>
                  <td class="c-total">{formatMoney(lineTotal(line))}</td>
                  {#if mode === "edit"}
                    <td class="c-action">
                      <button
                        type="button"
                        class="remove-btn"
                        aria-label="Remove {line.name}"
                        onclick={() => removeLine(line)}>✕</button
                      >
                    </td>
                  {/if}
                </tr>
              {:else}
                <tr>
                  <td colspan={mode === "edit" ? 7 : 6} class="cell-sub-text">
                    No labour, items, or assemblies yet.
                  </td>
                </tr>
              {/each}
            </tbody>
            {#if mode === "edit"}
              <tfoot>
                <tr class="add-row">
                  <td colspan="3" class="add-picker">
                    <Combobox
                      ariaLabel="Labour, item, or assembly to add"
                      placeholder="Add labour, item or assembly…"
                      options={lineOptions}
                      bind:value={newLine}
                    />
                  </td>
                  <td>
                    <input
                      class="form-input qty-input"
                      type="number"
                      min="1"
                      step="1"
                      aria-label="Quantity to add"
                      bind:value={newQuantity}
                    />
                  </td>
                  <td></td>
                  <td class="c-total">
                    <button
                      type="button"
                      class="btn btn-secondary btn-sm"
                      disabled={!newLine || !quantityValid(newQuantity)}
                      onclick={addLine}>Add</button
                    >
                  </td>
                  <td></td>
                </tr>
              </tfoot>
            {/if}
          </table>
        </div>
      </div>

      <aside class="service-card service-price">
        <h2 class="input-label">Price</h2>
        <dl class="price-rows">
          <div>
            <dt>Labour</dt>
            <dd>{formatMoney(sums.labour)}</dd>
          </div>
          <div>
            <dt>Items</dt>
            <dd>{formatMoney(sums.item)}</dd>
          </div>
          <div>
            <dt>Assemblies</dt>
            <dd>{formatMoney(sums.assembly)}</dd>
          </div>
          <div>
            <dt>Calculated price</dt>
            <dd>{formatMoney(sums.calculated)}</dd>
          </div>
          <div>
            <dt>Duration</dt>
            <dd>{formatDuration(sums.duration)}</dd>
          </div>
        </dl>
        <hr />
        {#if mode === "edit"}
          <div class="field">
            <span class="input-label">Manual price</span>
            <input
              class={["form-input", { invalid: !priceValid }]}
              type="text"
              inputmode="decimal"
              aria-label="Manual price"
              placeholder="Use calculated price"
              bind:value={draft.priceText}
              onfocus={() => (typingPrice = true)}
              onblur={() => (typingPrice = false)}
            />
            {#if !priceValid}
              <span class="price-error"
                >Enter a price such as 89.99, or leave the field empty.</span
              >
            {:else if typingPrice}
              <span class="price-reference"
                >Current price: <b
                  >{complete?.currentPrice == null
                    ? "not on the web yet"
                    : formatMoney(complete.currentPrice)}</b
                ></span
              >
            {/if}
          </div>
        {:else if manualPrice !== null}
          <dl class="price-rows">
            <div>
              <dt>Manual price</dt>
              <dd>{formatMoney(manualPrice)}</dd>
            </div>
          </dl>
        {/if}
        <hr />
        <dl class="price-rows">
          {#if mode === "edit"}
            <div class="price-new">
              <dt>New price</dt>
              <dd>{formatMoney(newPrice)}</dd>
            </div>
          {/if}
          <div>
            <dt>Current price</dt>
            {#if complete?.currentPrice == null}
              <dd class="price-none">not on the web yet</dd>
            {:else}
              <dd>{formatMoney(complete.currentPrice)}</dd>
            {/if}
          </div>
        </dl>
      </aside>
    </div>
  {/if}
</section>

{#if dialog === "publish" && draft}
  <PublishDialog
    serviceName={draft.name.trim()}
    {newPrice}
    currentPrice={complete?.currentPrice ?? null}
    {busy}
    onconfirm={onPublish}
    oncancel={() => (dialog = null)}
  />
{:else if dialog === "delete" && draft}
  <ConfirmDialog
    title="Delete {draft.name.trim() || 'this draft'}?"
    confirmLabel="Delete"
    {busy}
    onconfirm={onDelete}
    oncancel={() => (dialog = null)}
  >
    <p>
      This draft was never published, it can be safely deleted. You cannot undo
      this.
    </p>
  </ConfirmDialog>
{/if}

<style>
  .service-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    padding: 20px 24px 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    background: var(--bg-page, #eef2f6);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }

  .service-back {
    font-size: var(--text-sm, 13px);
    font-weight: 600;
    color: var(--accent-primary, #2563eb);
    text-decoration: none;
    align-self: flex-start;
  }

  .service-header {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .service-title {
    flex: 1 1 auto;
    min-width: 0;
  }
  .service-title-line {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .service-title h1 {
    margin: 0;
    font-size: var(--text-xl, 22px);
    color: var(--text-title, #0f172a);
  }
  .service-subtitle {
    margin: 6px 0 0;
    font-size: var(--text-xs, 12px);
    color: var(--text-muted, #64748b);
  }
  .service-changes {
    font-size: 12px;
    font-weight: 500;
    color: var(--status-awaiting, #d97706);
  }
  .service-actions {
    display: flex;
    gap: 12px;
  }

  .service-error {
    margin: 0;
    font-size: var(--text-sm, 13px);
    color: var(--status-critical, #dc2626);
  }

  .service-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: 16px;
    align-items: start;
  }
  .service-main {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }
  .service-card {
    background: var(--surface-main, #ffffff);
    border: 1px solid var(--border-color, #e2e8f0);
    border-radius: var(--radius-lg, 6px);
    box-sizing: border-box;
  }

  .service-details {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .details-row {
    display: flex;
    gap: 12px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .field-name {
    flex: 3 1 0;
  }
  .field-category,
  .field-employee {
    flex: 2 1 0;
  }
  .field-text {
    flex: 1 1 0;
  }
  .field-label-row {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .notes-saved {
    font-size: 11px;
    font-weight: 500;
    color: var(--status-completed, #16a34a);
  }
  .field-area {
    height: 60px;
    padding-top: 8px;
    resize: vertical;
  }
  .field-value {
    font-size: var(--text-sm, 13px);
    color: var(--text-title, #0f172a);
  }

  .service-contents {
    padding-top: 14px;
  }
  .contents-title {
    margin: 0 0 10px 16px;
  }
  .contents-table {
    table-layout: fixed;
  }
  .c-type {
    width: 10%;
  }
  .c-name {
    width: 30%;
  }
  .c-sku {
    width: 15%;
  }
  .c-qty {
    width: 10%;
  }
  .c-unit {
    width: 13%;
  }
  .c-total,
  .c-action {
    text-align: center;
  }
  .c-action {
    width: 8%;
  }
  .qty-input {
    width: 56px;
    height: 30px;
    padding: 0 8px;
  }
  .invalid {
    border-color: var(--status-critical, #dc2626);
  }
  .remove-btn {
    border: none;
    background: none;
    cursor: pointer;
    color: var(--text-muted, #64748b);
    font-size: 13px;
  }

  /* Footer cells get same padding and first-cell edge as body rows
     (data_table.css styles tbody cells only), so Qty lines up and picker
     text starts under Type text. */
  .add-row td {
    padding: 8px 12px;
    border-top: 1px solid var(--border-color, #e2e8f0);
  }
  .add-row td:first-child {
    border-left: 3px solid transparent;
  }
  .add-row .add-picker {
    padding-left: 0;
  }

  .service-price {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .service-price h2 {
    margin: 0;
  }
  .price-rows {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: var(--text-sm, 13px);
  }
  .price-rows div {
    display: flex;
    justify-content: space-between;
  }
  .price-rows dt {
    color: var(--text-body, #334155);
  }
  .price-rows dd {
    margin: 0;
    font-weight: 600;
    color: var(--text-title, #0f172a);
  }
  .price-new dd {
    font-weight: 700;
    color: var(--status-awaiting, #d97706);
  }
  .price-rows .price-none {
    font-weight: 400;
    color: var(--text-muted, #64748b);
  }
  .price-reference {
    font-size: var(--text-xs, 12px);
    color: var(--text-muted, #64748b);
  }
  .price-reference b {
    color: var(--text-body, #334155);
  }
  .price-error {
    font-size: var(--text-xs, 12px);
    color: var(--status-critical, #dc2626);
  }
  hr {
    width: 100%;
    margin: 0;
    border: none;
    border-top: 1px solid var(--border-color, #e2e8f0);
  }
</style>
