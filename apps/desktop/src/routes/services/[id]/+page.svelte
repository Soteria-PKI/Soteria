<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import Banner from "$lib/components/Banner.svelte";
  import Combobox, { type ComboOption } from "$lib/components/Combobox.svelte";
  import Dialog from "$lib/components/Dialog.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import PublishDialog from "$lib/components/PublishDialog.svelte";
  import VersionHistory from "$lib/components/VersionHistory.svelte";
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
  // Version restored into working copy since last load (version history).
  let restoredFrom = $state<number | null>(null);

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

  /** Reads one working copy; error when it does not exist. */
  async function readService(id: number): Promise<CompleteService> {
    const found = await invoke<CompleteService | null>(
      "read_one_complete_service",
      { id },
    );
    if (!found) throw new Error(`Service ${id} not found`);
    return found;
  }

  /** Shows a working copy read from Rust. Mode does not change. */
  function show(found: CompleteService) {
    complete = found;
    draft = toDraft(found);
    notes = found.service.notesInternal ?? "";
    notesState = "idle";
  }

  async function load(id: string) {
    loading = true;
    error = null;
    restoredFrom = null;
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
        const found = await readService(Number(id));
        show(found);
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

  // Copies a version into working copy, then reads it again. Page stays
  // mounted (no load), so version history stays open and shows result.
  const onRestoreVersion = (versionNumber: number) =>
    run(async () => {
      const id = complete!.service.id;
      await invoke("restore_service_version", { id, versionNumber });
      show(await readService(id));
      restoredFrom = versionNumber;
    });

  // Working copy row shows for a draft or a service with changes.
  const workingCopy = $derived(
    status === SERVICE_STATUS.draft || !!complete?.hasUnpublishedChanges,
  );
  const restoreBlocked = $derived(
    status === SERVICE_STATUS.archived
      ? "Restore the service before you restore a version of it"
      : dirty
        ? "Save your changes before you restore a version"
        : undefined,
  );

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

{#snippet statusPill()}
  {#if status === SERVICE_STATUS.draft}
    <span class="status-pill status-pill-neutral">Draft</span>
  {:else if status === SERVICE_STATUS.archived}
    <span class="status-pill status-pill-archived">Archived</span>
  {:else if complete?.hasUnpublishedChanges}
    <span class="status-text status-text-awaiting">Unpublished changes</span>
  {:else}
    <span class="status-pill status-pill-completed">Published</span>
  {/if}
{/snippet}

<!-- A versioned service shows its subtitle as version history trigger (Q4) -->
{#snippet versionTrigger()}
  {#if complete}
    <VersionHistory
      serviceId={complete.service.id}
      {subtitle}
      {workingCopy}
      {restoredFrom}
      {restoreBlocked}
      onrestore={onRestoreVersion}
      onerror={(message) => (error = message)}
    />
  {/if}
{/snippet}

{#snippet headerActions()}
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
{/snippet}

<section class="service-screen">
  {#if loading}
    <PageHeader
      backHref="/services"
      backLabel="Back to services"
      showTitle={false}
    />
    <p class="empty-state">Loading…</p>
  {:else if !draft}
    <PageHeader
      backHref="/services"
      backLabel="Back to services"
      showTitle={false}
    />
    <Banner tone="error"><p>{error ?? "Service not found."}</p></Banner>
  {:else}
    <div class="service-body">
      <!-- Page header and Banner sit in main column only (G11) -->
      <div class="service-top">
        <PageHeader
          backHref="/services"
          backLabel="Back to services"
          title={draft.name.trim() || "New service"}
          subtitle={hasHistory ? undefined : subtitle}
          subtitleTrigger={hasHistory ? versionTrigger : undefined}
          status={statusPill}
          actions={headerActions}
        />
        {#if error}
          <Banner tone="error"><p>{error}</p></Banner>
        {/if}
      </div>

      <div class="service-main">
        <div class="card card-pad-lg service-details">
          <div class="details-row">
            <div class="field field-name">
              <span class="input-label">Name</span>
              {#if mode === "edit"}
                <input
                  class="form-input"
                  aria-label="Name"
                  aria-invalid={draft.name.trim() === ""}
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
                  <span
                    class="status-text status-text-2xs status-text-completed"
                    >Saved</span
                  >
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

        <div class="card contents">
          <h2 class="card-title contents-title">Contents</h2>
          <table class="data-table contents-table">
            <thead>
              <tr>
                <th class="c-type">Type</th>
                <th>Name</th>
                <th class="c-sku">SKU</th>
                <th class="c-qty">Qty</th>
                <th class="c-money cell-money">Unit price</th>
                <th class="c-money cell-money">Total</th>
                {#if mode === "edit"}<th class="c-action"></th>{/if}
              </tr>
            </thead>
            <tbody>
              <!-- Add line on top, so long lists need no scroll (user rule) -->
              {#if mode === "edit"}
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
                      aria-invalid={!quantityValid(newQuantity)}
                      bind:value={newQuantity}
                    />
                  </td>
                  <td></td>
                  <td></td>
                  <td class="c-action">
                    <button
                      type="button"
                      class="btn btn-secondary btn-sm"
                      disabled={!newLine || !quantityValid(newQuantity)}
                      onclick={addLine}>Add</button
                    >
                  </td>
                </tr>
              {/if}
              {#each draft.lines as line (lineKey(line))}
                <tr>
                  <td class="cell-sub-text">{KIND_LABEL[line.kind]}</td>
                  <td><span class="cell-primary-text">{line.name}</span></td>
                  <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
                  <td>
                    {#if mode === "edit"}
                      <input
                        class="form-input qty-input"
                        aria-invalid={!quantityValid(line.quantity)}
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
                  <td class="cell-money">{formatMoney(line.unitPrice)}</td>
                  <td class="cell-money">{formatMoney(lineTotal(line))}</td>
                  {#if mode === "edit"}
                    <td class="c-action">
                      <button
                        type="button"
                        class="icon-btn icon-btn-ghost icon-btn-xs"
                        aria-label="Remove {line.name}"
                        onclick={() => removeLine(line)}
                      >
                        <Icon name="close" size="sm" />
                      </button>
                    </td>
                  {/if}
                </tr>
              {:else}
                <tr class="state-row">
                  <td colspan={mode === "edit" ? 7 : 6}>
                    <p class="empty-state">
                      No labour, items, or assemblies yet.
                    </p>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>

      <aside class="card card-pad-lg price-panel">
        <h2 class="card-title">Price</h2>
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
              class="form-input"
              aria-invalid={!priceValid}
              type="text"
              inputmode="decimal"
              aria-label="Manual price"
              placeholder="Use calculated price"
              bind:value={draft.priceText}
              onfocus={() => (typingPrice = true)}
              onblur={() => (typingPrice = false)}
            />
            {#if !priceValid}
              <span class="help-text help-text-error"
                >Enter a price such as 89.99, or leave the field empty.</span
              >
            {:else if typingPrice}
              <span class="help-text"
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
  <Dialog
    title="Delete {draft.name.trim() || 'this draft'}?"
    tone="danger"
    confirmLabel="Delete"
    {busy}
    onconfirm={onDelete}
    oncancel={() => (dialog = null)}
  >
    <p>
      This draft was never published, it can be safely deleted. You cannot undo
      this.
    </p>
  </Dialog>
{/if}

<style>
  /* Page shell detail-with-panel */
  .service-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    padding: var(--layout-page-padding);
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    background: var(--bg-page);
  }

  /* Header and Banner over main column; Price panel starts at first card */
  .service-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--layout-side-panel-width);
    grid-template-areas:
      "top ."
      "main panel";
    gap: var(--space-16);
    align-items: start;
  }
  .service-top {
    grid-area: top;
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    min-width: 0;
  }
  .service-main {
    grid-area: main;
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    min-width: 0;
  }

  .service-details {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }
  .details-row {
    display: flex;
    gap: var(--space-12);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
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
  .field-area {
    height: auto;
    min-height: var(--field-textarea-height);
    padding: var(--space-8) var(--space-12);
    resize: vertical;
  }
  .field-value {
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
  }

  /* Contents table (C16): own card look (no overflow clip, so add line
     picker list can open over lines), token column widths */
  .contents {
    padding-top: var(--space-16);
  }
  .contents-title {
    margin: 0 0 var(--space-10) var(--space-16);
  }
  .contents-table {
    table-layout: fixed;
  }
  .c-type {
    width: var(--table-col-type-width);
  }
  .c-sku {
    width: var(--table-col-sku-width);
  }
  .c-qty,
  .c-action {
    width: var(--table-col-narrow-width);
  }
  .c-money {
    width: var(--table-col-money-width);
  }
  .c-action {
    text-align: right;
  }
  .qty-input {
    width: var(--field-qty-width);
    height: var(--control-height-sm);
    padding: 0 var(--space-12);
    text-align: right;
  }

  .add-row td {
    padding-top: var(--space-8);
    padding-bottom: var(--space-8);
  }
  .add-row .add-picker {
    padding-left: 0;
  }
  .contents-table .add-row:hover,
  .contents-table .state-row:hover {
    background: none;
  }
  .state-row td {
    padding: var(--space-12);
  }

  /* Price panel (C18) */
  .price-panel {
    grid-area: panel;
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }
  .price-panel .card-title {
    margin: 0;
  }
  .price-rows {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
    font-size: var(--text-sm);
  }
  .price-rows div {
    display: flex;
    justify-content: space-between;
  }
  .price-rows dt {
    color: var(--text-body);
  }
  .price-rows dd {
    margin: 0;
    font-weight: var(--font-weight-semibold);
    color: var(--text-title);
    font-variant-numeric: tabular-nums;
  }
  .price-new dd {
    font-weight: var(--font-weight-bold);
    color: var(--status-awaiting-strong);
  }
  .price-rows .price-none {
    font-weight: var(--font-weight-regular);
    color: var(--text-muted);
  }

  /* Help text (F10) */
  .help-text {
    font-size: var(--text-xs);
    line-height: var(--line-height-normal);
    color: var(--text-muted);
  }
  .help-text b {
    color: var(--text-body);
  }
  .help-text-error {
    color: var(--status-critical);
  }

  /* Divider (N8) */
  hr {
    width: 100%;
    margin: 0;
    border: none;
    border-top: var(--border-width) solid var(--border-color);
  }
</style>
