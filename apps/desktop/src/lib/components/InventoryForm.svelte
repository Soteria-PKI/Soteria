<script module lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import {
    type FieldErrors,
    FORM_FIELDS,
    type FormField,
    type InventoryType,
    lineQuantityError,
    tagsSnapshot,
    validateForm,
  } from "$lib/inventory";
  import type { Assembly } from "$lib/types/Assembly";
  import type { CompleteAssemblyInput } from "$lib/types/CompleteAssemblyInput";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Labour } from "$lib/types/Labour";
  import type { NewInventoryRecord } from "$lib/types/NewInventoryRecord";

  /** One item on an assembly. Price and cost are current item values. */
  export type AssemblyLine = {
    itemId: number;
    name: string;
    sku: string | null;
    price: number | null;
    cost: number | null;
    /** Null while its input is empty. */
    quantity: number | null;
  };

  /**
   * Values of create and edit forms of all 4 types: `InventoryForm` of
   * inventory.ts, plus Selects and assembly lines. Number inputs give null
   * while empty.
   */
  export type InventoryValues = {
    name: string;
    sku: string;
    price: number | null;
    cost: number | null;
    quantity: number | null;
    lowStockAt: number | null;
    containedItemId: number | null;
    containedQuantity: number | null;
    duration: number | null;
    discountId: number | null;
    taxClassId: number | null;
    lines: AssemblyLine[];
    /** Tag names; a name that no tag has makes a new tag at save. */
    tags: string[];
  };

  export type FormMode = "create" | "edit";

  /** Fields that any of 4 record types can have. */
  type AnyRecord = {
    sku: string | null;
    name: string;
    cost: number | null;
    price: number | null;
    discountId: number | null;
    taxClassId: number | null;
    quantity?: number | null;
    lowStockAt?: number | null;
    containedItemId?: number | null;
    containedQuantity?: number | null;
    duration?: number | null;
  };

  export const emptyValues = (): InventoryValues => ({
    name: "",
    sku: "",
    price: null,
    cost: null,
    quantity: null,
    lowStockAt: null,
    containedItemId: null,
    containedQuantity: null,
    duration: null,
    discountId: null,
    taxClassId: null,
    lines: [],
    tags: [],
  });

  export const valuesOf = (
    record: AnyRecord,
    lines: AssemblyLine[] = [],
    tags: string[] = [],
  ): InventoryValues => ({
    name: record.name,
    sku: record.sku ?? "",
    price: record.price,
    cost: record.cost,
    quantity: record.quantity ?? null,
    lowStockAt: record.lowStockAt ?? null,
    containedItemId: record.containedItemId ?? null,
    containedQuantity: record.containedQuantity ?? null,
    duration: record.duration ?? null,
    discountId: record.discountId,
    taxClassId: record.taxClassId,
    lines,
    tags,
  });

  /** Number input value: empty, undefined or NaN gives null. */
  const num = (value: number | null | undefined) =>
    value === null || value === undefined || Number.isNaN(value) ? null : value;

  /**
   * Same text for same values of fields that `type` saves, whatever empty
   * number inputs hold. Fields of other types, line order, and tag order and
   * case do not count.
   */
  export function snapshot(type: InventoryType, v: InventoryValues) {
    const { required, optional } = FORM_FIELDS[type];
    const kept: Partial<Record<FormField, string | number | null>> = {};
    for (const field of [...required, ...optional]) {
      const value = v[field];
      kept[field] = typeof value === "string" ? value : num(value);
    }
    const lines =
      type === "assembly"
        ? v.lines
            .map((l): [number, number | null] => [l.itemId, num(l.quantity)])
            .sort((a, b) => a[0] - b[0])
        : [];
    return JSON.stringify({
      kept,
      discountId: v.discountId,
      taxClassId: v.taxClassId,
      lines,
      tags: tagsSnapshot(v.tags),
    });
  }

  export function formErrors(
    type: InventoryType,
    v: InventoryValues,
    mode: FormMode,
  ): FieldErrors {
    const errors = validateForm(type, v);
    const quantity = num(v.quantity);
    if (
      mode === "create" &&
      FORM_FIELDS[type].optional.includes("quantity") &&
      quantity !== null &&
      quantity < 0
    ) {
      errors.quantity =
        "Enter a whole number, 0 or more, or leave the field empty.";
    }
    return errors;
  }

  export const isValid = (
    type: InventoryType,
    v: InventoryValues,
    mode: FormMode,
  ) =>
    Object.keys(formErrors(type, v, mode)).length === 0 &&
    (type !== "assembly" ||
      v.lines.every((l) => lineQuantityError(l.quantity) === null));

  const stock = (v: InventoryValues) => num(v.quantity) ?? 0;

  export const toItem = (id: number, v: InventoryValues): Item => ({
    id,
    sku: v.sku.trim(),
    name: v.name.trim(),
    cost: num(v.cost),
    price: num(v.price),
    quantity: stock(v),
    discountId: v.discountId,
    taxClassId: v.taxClassId,
    lowStockAt: num(v.lowStockAt),
  });

  export const toBox = (id: number, v: InventoryValues): ItemBox => ({
    ...toItem(id, v),
    containedItemId: v.containedItemId,
    containedQuantity: num(v.containedQuantity),
  });

  export const toLabour = (id: number, v: InventoryValues): Labour => ({
    id,
    sku: v.sku.trim(),
    name: v.name.trim(),
    cost: num(v.cost),
    price: num(v.price),
    duration: num(v.duration),
    discountId: v.discountId,
    taxClassId: v.taxClassId,
  });

  /** `price` is manual price; cost is calculated by Rust at save. */
  export function toAssemblyInput(
    id: number,
    v: InventoryValues,
  ): CompleteAssemblyInput {
    const assembly: Assembly = {
      id,
      sku: v.sku.trim(),
      name: v.name.trim(),
      cost: null,
      price: num(v.price),
      discountId: v.discountId,
      taxClassId: v.taxClassId,
      quantity: stock(v),
      lowStockAt: num(v.lowStockAt),
    };
    return {
      assembly,
      items: v.lines.map((l) => ({
        itemId: l.itemId,
        quantity: num(l.quantity) ?? 1,
      })),
    };
  }

  /** Record for a type change. Labour never changes type. */
  export function toNewRecord(
    type: InventoryType,
    v: InventoryValues,
  ): NewInventoryRecord {
    switch (type) {
      case "item":
        return { item: toItem(0, v) };
      case "box":
        return { box: toBox(0, v) };
      case "assembly":
        return { assembly: toAssemblyInput(0, v) };
      case "labour":
        throw new Error("Labour cannot change type");
    }
  }

  /** Error text of Rust when another record has a SKU. */
  export const SKU_IN_USE = "This SKU is already in use.";

  /**
   * Throws SKU_IN_USE when a record other than `exceptId` of `exceptType`
   * has `sku`. Generic create and update commands do not check it.
   */
  export async function checkSku(
    sku: string,
    exceptType: InventoryType | null,
    exceptId: number | null,
  ) {
    const taken = await invoke<boolean>("sku_in_use", {
      sku,
      exceptType,
      exceptId,
    });
    if (taken) throw new Error(SKU_IN_USE);
  }

  /**
   * Error text of Rust when assembly lines change while a service order that
   * holds stock uses assembly; edit screen shows it as info.
   */
  export const LINES_HELD =
    "Finish or return the service orders that use this assembly to change its items.";

  /** Error text of Rust when assembly lines change while kits are in stock. */
  export const KITS_IN_STOCK = "Unbuild all kits to change the items.";

  /** Error text of Rust when a record with stock changes type (SS-258). */
  export const STOCK_NOT_ZERO =
    "Set the stock to 0 before you change the type.";
</script>

<script lang="ts">
  // Form of create and edit screens for item, box, labour and assembly
  // (SS-210). Page gives header (Page header and Banners) and saves; this
  // component lays out cards, assembly Contents table and Price panel. Tags
  // (SS-262) are saved by page too.
  import type { Snippet } from "svelte";
  import {
    NUMBER_ERROR,
    type NumberField,
    TYPE_LABEL,
    TYPE_TONE,
  } from "$lib/inventory";
  import { formatMoney } from "$lib/services";
  import type { Discount } from "$lib/types/Discount";
  import type { TaxClass } from "$lib/types/TaxClass";
  import type { Vendor } from "$lib/types/Vendor";
  import Combobox, { type ComboOption } from "./Combobox.svelte";
  import Icon from "./Icon.svelte";
  import Select, { type SelectOption } from "./Select.svelte";
  import TagSelect from "./TagSelect.svelte";
  import VendorLinks from "./VendorLinks.svelte";

  let {
    type,
    values = $bindable(),
    mode,
    typeOptions = null,
    typeLocked = null,
    ontypechange,
    selfItemId = null,
    linesLocked = false,
    items,
    vendors = [],
    vendorLinks = null,
    tagOptions = [],
    tagQuery = $bindable(""),
    taxClasses,
    discounts,
    skuError = $bindable(null),
    badInputs = $bindable([]),
    header,
    stockActions,
    stockHelp = null,
    readOnly = false,
  }: {
    /** Type whose fields show. */
    type: InventoryType;
    values: InventoryValues;
    mode: FormMode;
    /** Choices of Type Select; null shows read-only Type field with pill. */
    typeOptions?: InventoryType[] | null;
    /** Reason Type Select is disabled; shown as help text under it. */
    typeLocked?: string | null;
    ontypechange?: (type: InventoryType) => void;
    /** Item on edit: it can not be inside a box or on an assembly. */
    selfItemId?: number | null;
    /** Assembly Contents read-only (see LINES_HELD, KITS_IN_STOCK). */
    linesLocked?: boolean;
    /** All items, archived ones too; pickers offer active ones only. */
    items: Item[];
    /** Vendors of Vendors card. */
    vendors?: Vendor[];
    /** Saved item or box whose vendor links show; null hides Vendors card. */
    vendorLinks?: { kind: "item" | "box"; id: number } | null;
    /** Names of existing tags, for Tags field. */
    tagOptions?: string[];
    /** Typed text of Tags field, not yet a tag (see TagSelect `query`). */
    tagQuery?: string;
    taxClasses: TaxClass[];
    discounts: Discount[];
    /** Duplicate SKU error; typing in SKU clears it. */
    skuError?: string | null;
    /**
     * Number inputs whose text is not a number (field name, or "line-<item
     * id>"). Their value reads as empty, so a page must not save while any.
     */
    badInputs?: string[];
    /** Page header and Banners, over main column. */
    header: Snippet;
    /** Buttons after stock fields of Inventory card (assembly Build, Unbuild). */
    stockActions?: Snippet;
    /** Help text under stockActions. */
    stockHelp?: string | null;
    /** Every field disabled, no add line (archived record, SS-264). */
    readOnly?: boolean;
  } = $props();

  const withPanel = $derived(type === "assembly");
  const locked = $derived(linesLocked || readOnly);
  const fields = $derived(FORM_FIELDS[type]);
  const has = (field: FormField) =>
    fields.required.includes(field) || fields.optional.includes(field);
  const hasStock = $derived(has("quantity"));
  const hasVendor = $derived(type === "item" || type === "box");

  // Create form shows an error once field was left or holds a value; edit
  // form shows all errors (an old row without SKU shows its error at once).
  let touched = $state<FormField[]>([]);
  const touch = (field: FormField) => {
    if (!touched.includes(field)) touched.push(field);
  };
  // WebKitGTK takes "12,50" in a number input, but its value reads as empty
  // (validity.badInput), as for an empty field. So ask inputs themselves.
  let root = $state<HTMLElement | null>(null);
  function recheck() {
    if (!root) return;
    const bad: string[] = [];
    root
      .querySelectorAll<HTMLInputElement>("input[data-number]")
      .forEach((input) => {
        if (input.validity.badInput) bad.push(input.dataset.number ?? "");
      });
    if (bad.join() !== badInputs.join()) badInputs = bad;
  }
  // Number inputs come and go with type and lines, without an input event.
  const inputsShown = $derived(
    `${type} ${values.lines.map((l) => l.itemId).join()}`,
  );
  $effect(() => {
    if (inputsShown) recheck();
  });

  const errors = $derived(formErrors(type, values, mode));
  function errorOf(field: FormField): string | undefined {
    if (field === "sku" && skuError) return skuError;
    if (badInputs.includes(field)) return NUMBER_ERROR[field as NumberField];
    const error = errors[field];
    if (!error) return undefined;
    const value = values[field];
    const filled =
      typeof value === "string" ? value.trim() !== "" : num(value) !== null;
    return mode === "edit" || touched.includes(field) || filled
      ? error
      : undefined;
  }

  const toId = (v: number | string | null) => (v === null ? null : Number(v));

  const typeSelectOptions = $derived<SelectOption[]>(
    (typeOptions ?? []).map((t) => ({ value: t, label: TYPE_LABEL[t] })),
  );
  const discountText = (d: Discount) =>
    d.amount === null
      ? (d.discountType ?? "Discount")
      : d.discountType?.toLowerCase().startsWith("percent")
        ? `${d.amount}%`
        : formatMoney(d.amount);
  const discountOptions = $derived<SelectOption[]>([
    { value: null, label: "No discount" },
    ...discounts.map((d) => ({ value: d.id, label: discountText(d) })),
  ]);
  const taxOptions = $derived<SelectOption[]>([
    { value: null, label: "None" },
    ...taxClasses.map((t) => ({
      value: t.id,
      label: t.class,
      hint: `${t.amount}%`,
    })),
  ]);
  // Pickers offer active items only (SS-264); a box keeps its archived item.
  const archivedIds = $derived(
    new Set(items.filter((i) => i.archived).map((i) => i.id)),
  );
  const otherItems = $derived(
    items.filter((i) => i.id !== selfItemId && !i.archived),
  );
  const boxItemOptions = $derived<SelectOption[]>(
    items
      .filter(
        (i) =>
          i.id !== selfItemId &&
          (!i.archived || i.id === values.containedItemId),
      )
      .map((i) => ({
        value: i.id,
        label: i.name,
        hint: i.archived ? "Archived" : (i.sku ?? undefined),
      })),
  );

  // Assembly Contents table: add line at top (user rule).
  let newLine = $state<number | string | null>(null);
  let newQuantity = $state<number | null>(1);
  const onAssembly = $derived(new Set(values.lines.map((l) => l.itemId)));
  const lineOptions = $derived<ComboOption[]>(
    otherItems.map((i) => ({
      value: i.id,
      label: i.name,
      hint: i.sku ?? undefined,
      disabled: onAssembly.has(i.id),
      disabledHint: "on assembly",
    })),
  );
  const canAdd = $derived(
    newLine !== null && lineQuantityError(newQuantity) === null,
  );

  function addLine() {
    const item = otherItems.find((i) => i.id === toId(newLine));
    if (!item || !canAdd || onAssembly.has(item.id)) return;
    values.lines.push({
      itemId: item.id,
      name: item.name,
      sku: item.sku,
      price: item.price,
      cost: item.cost,
      quantity: newQuantity,
    });
    values.lines.sort((a, b) => a.name.localeCompare(b.name));
    newLine = null;
    newQuantity = 1;
  }

  const removeLine = (line: AssemblyLine) => {
    values.lines = values.lines.filter((l) => l.itemId !== line.itemId);
  };

  const lineSum = (key: "price" | "cost") =>
    values.lines.reduce(
      (sum, l) => sum + (l[key] ?? 0) * (num(l.quantity) ?? 0),
      0,
    );
  const itemsSum = $derived(lineSum("price"));
  const costSum = $derived(lineSum("cost"));
  const manualPrice = $derived(errors.price ? null : num(values.price));
  const finalPrice = $derived(manualPrice ?? itemsSum);
</script>

{#snippet error(field: FormField)}
  {@const text = errorOf(field)}
  {#if text}
    <span class="help-text help-text-error">{text}</span>
  {/if}
{/snippet}

{#snippet moneyField(field: "price" | "cost", label: string)}
  <div class="field" onfocusout={() => touch(field)}>
    <label class="input-label" for="inv-{field}">{label} (optional)</label>
    <div class="money-field">
      <span class="money-prefix">$</span>
      <input
        id="inv-{field}"
        class="form-input"
        type="number"
        min="0"
        step="0.01"
        placeholder="0.00"
        aria-invalid={!!errorOf(field)}
        data-number={field}
        bind:value={values[field]}
      />
    </div>
    {@render error(field)}
  </div>
{/snippet}

{#snippet wholeField(
  field: "quantity" | "lowStockAt" | "containedQuantity" | "duration",
  label: string,
  min: number | undefined,
)}
  <div class="field field-hug" onfocusout={() => touch(field)}>
    <label class="input-label" for="inv-{field}">{label}</label>
    <input
      id="inv-{field}"
      class="form-input qty-input"
      type="number"
      {min}
      step="1"
      aria-invalid={!!errorOf(field)}
      data-number={field}
      bind:value={values[field]}
    />
    {@render error(field)}
  </div>
{/snippet}

{#snippet discountAndTax()}
  <div class="field">
    <label class="input-label" for="inv-discount">Discount (optional)</label>
    <Select
      id="inv-discount"
      options={discountOptions}
      value={values.discountId}
      onchange={(v) => (values.discountId = toId(v))}
    />
  </div>
  <div class="field">
    <label class="input-label" for="inv-tax">Tax class (optional)</label>
    <Select
      id="inv-tax"
      options={taxOptions}
      value={values.taxClassId}
      onchange={(v) => (values.taxClassId = toId(v))}
    />
  </div>
{/snippet}

<div
  class={["inv-body", { "with-panel": withPanel }]}
  bind:this={root}
  oninput={recheck}
  onchange={recheck}
  onfocusout={recheck}
>
  <div class="inv-top">{@render header()}</div>

  <!-- A disabled fieldset makes every input in it read-only at once. -->
  <fieldset class="inv-main" disabled={readOnly}>
    <section class="card card-pad-md">
      <h2 class="card-title">Details</h2>
      <div class="form-row">
        <div class="field field-type">
          {#if typeOptions}
            <label class="input-label" for="inv-type">Type</label>
            <Select
              id="inv-type"
              options={typeSelectOptions}
              value={type}
              disabled={!!typeLocked}
              onchange={(t) => ontypechange?.(t as InventoryType)}
            />
            {#if typeLocked}
              <span class="help-text">{typeLocked}</span>
            {/if}
          {:else}
            <span class="input-label" id="inv-type-label">Type</span>
            <div class="read-only-field" aria-labelledby="inv-type-label">
              <span class="status-pill status-pill-{TYPE_TONE[type]}"
                >{TYPE_LABEL[type]}</span
              >
            </div>
          {/if}
        </div>
        <div class="field field-fill" onfocusout={() => touch("name")}>
          <label class="input-label" for="inv-name">Name</label>
          <input
            id="inv-name"
            class="form-input"
            aria-invalid={!!errorOf("name")}
            bind:value={values.name}
          />
          {@render error("name")}
        </div>
        <div class="field" onfocusout={() => touch("sku")}>
          <label class="input-label" for="inv-sku">SKU</label>
          <input
            id="inv-sku"
            class="form-input"
            placeholder="Enter a SKU"
            aria-invalid={!!errorOf("sku")}
            bind:value={values.sku}
            oninput={() => (skuError = null)}
          />
          {@render error("sku")}
        </div>
      </div>
      <div class="form-row">
        <div class="field field-fill">
          <label class="input-label" for="inv-tags">Tags (optional)</label>
          <TagSelect
            id="inv-tags"
            options={tagOptions}
            bind:value={values.tags}
            bind:query={tagQuery}
            allowNew
            placeholder="Add a tag…"
            disabled={readOnly}
          />
        </div>
      </div>
    </section>

    {#if type === "assembly"}
      <section class="card card-pad-md">
        <h2 class="card-title">Tax and discount</h2>
        <div class="form-row">{@render discountAndTax()}</div>
      </section>
    {:else}
      <section class="card card-pad-md">
        <h2 class="card-title">Price</h2>
        <div class="form-row">
          {@render moneyField("price", "Price")}
          {@render moneyField("cost", "Cost")}
          {@render discountAndTax()}
        </div>
      </section>
    {/if}

    {#if type === "box"}
      <section class="card card-pad-md">
        <h2 class="card-title">Box contents</h2>
        <div class="form-row">
          <div
            class="field field-fill"
            onfocusout={() => touch("containedItemId")}
          >
            <label class="input-label" for="inv-contained">Item inside</label>
            <Select
              id="inv-contained"
              options={boxItemOptions}
              placeholder="Choose an item"
              invalid={!!errorOf("containedItemId")}
              value={values.containedItemId}
              onchange={(v) => (values.containedItemId = toId(v))}
            />
            {@render error("containedItemId")}
          </div>
          {@render wholeField("containedQuantity", "Items per box", 1)}
        </div>
      </section>
    {/if}

    {#if hasStock}
      <section class="card card-pad-md">
        <h2 class="card-title">Inventory</h2>
        <div class="form-row">
          {@render wholeField(
            "quantity",
            mode === "create" ? "Starting quantity (optional)" : "In stock",
            mode === "create" ? 0 : undefined,
          )}
          {@render wholeField("lowStockAt", "Low stock at (optional)", 0)}
          {#if stockActions}
            <div class="field field-hug">
              <!-- Empty label keeps buttons in line with inputs -->
              <span class="input-label" aria-hidden="true">&nbsp;</span>
              <div class="stock-actions">{@render stockActions()}</div>
              {#if stockHelp}
                <span class="help-text">{stockHelp}</span>
              {/if}
            </div>
          {/if}
        </div>
      </section>
    {/if}

    {#if hasVendor && vendorLinks}
      <VendorLinks kind={vendorLinks.kind} id={vendorLinks.id} {vendors} />
    {/if}

    {#if type === "labour"}
      <section class="card card-pad-md">
        <h2 class="card-title">Work</h2>
        <div class="form-row">
          {@render wholeField("duration", "Duration (min)", 1)}
        </div>
      </section>
    {/if}

    {#if type === "assembly"}
      <div class="contents-card">
        <h2 class="card-title">Contents</h2>
        <table class="data-table contents-table">
          <thead>
            <tr>
              <th>Name</th>
              <th class="col-sku">SKU</th>
              <th class="col-qty">Qty</th>
              <th class="col-money cell-money">Unit price</th>
              <th class="col-money cell-money">Cost</th>
              <th class="col-money cell-money">Total</th>
              <th class="col-action"></th>
            </tr>
          </thead>
          <tbody>
            {#if !locked}
              <tr class="add-row">
                <td colspan="2">
                  <Combobox
                    ariaLabel="Item to add"
                    placeholder="Add an item…"
                    options={lineOptions}
                    bind:value={newLine}
                  />
                </td>
                <td class="col-qty">
                  <input
                    class="form-input qty-input-sm"
                    type="number"
                    min="1"
                    step="1"
                    aria-label="Quantity to add"
                    aria-invalid={lineQuantityError(newQuantity) !== null}
                    bind:value={newQuantity}
                    onkeydown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        addLine();
                      }
                    }}
                  />
                </td>
                <td></td>
                <td></td>
                <td></td>
                <td class="col-action">
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    disabled={!canAdd}
                    onclick={addLine}>Add</button
                  >
                </td>
              </tr>
            {/if}
            {#each values.lines as line (line.itemId)}
              <tr>
                <td>
                  <span class="line-name">
                    <span class="cell-primary-text">{line.name}</span>
                    {#if archivedIds.has(line.itemId)}
                      <span class="status-text status-text-awaiting"
                        >Archived</span
                      >
                    {/if}
                  </span>
                </td>
                <td class="col-sku cell-sub-text">{line.sku?.trim() || "—"}</td>
                <td class="col-qty">
                  {#if locked}
                    {line.quantity}
                  {:else}
                    <input
                      class="form-input qty-input-sm"
                      type="number"
                      min="1"
                      step="1"
                      aria-label="Quantity of {line.name}"
                      aria-invalid={lineQuantityError(line.quantity) !== null}
                      data-number="line-{line.itemId}"
                      bind:value={line.quantity}
                    />
                  {/if}
                </td>
                <td class="cell-money">{formatMoney(line.price ?? 0)}</td>
                <td class="cell-money">{formatMoney(line.cost ?? 0)}</td>
                <td class="cell-money">
                  {formatMoney((line.price ?? 0) * (num(line.quantity) ?? 0))}
                </td>
                <td class="col-action">
                  {#if !locked}
                    <button
                      type="button"
                      class="icon-btn icon-btn-ghost icon-btn-xs"
                      aria-label="Remove {line.name}"
                      onclick={() => removeLine(line)}
                    >
                      <Icon name="close" size="sm" />
                    </button>
                  {/if}
                </td>
              </tr>
            {:else}
              <tr class="state-row">
                <td colspan="7"><p class="empty-state">No items yet.</p></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </fieldset>

  {#if withPanel}
    <aside class="card card-pad-lg price-panel">
      <h2 class="card-title">Price</h2>
      <dl class="price-rows">
        <div>
          <dt>Items ({values.lines.length})</dt>
          <dd>{formatMoney(itemsSum)}</dd>
        </div>
        <div>
          <dt>Calculated price</dt>
          <dd>{formatMoney(itemsSum)}</dd>
        </div>
        <div>
          <dt>Cost of items</dt>
          <dd>{formatMoney(costSum)}</dd>
        </div>
      </dl>
      <hr />
      <div class="field" onfocusout={() => touch("price")}>
        <label class="input-label" for="inv-manual-price"
          >Manual price (optional)</label
        >
        <div class="money-field">
          <span class="money-prefix">$</span>
          <input
            id="inv-manual-price"
            class="form-input"
            type="number"
            min="0"
            step="0.01"
            placeholder="Use calculated price"
            disabled={readOnly}
            aria-invalid={!!errorOf("price")}
            data-number="price"
            bind:value={values.price}
          />
        </div>
        {@render error("price")}
      </div>
      <hr />
      <dl class="price-rows">
        <div class="price-new">
          <dt>Price</dt>
          <dd>{formatMoney(finalPrice)}</dd>
        </div>
      </dl>
    </aside>
  {/if}
</div>

<style>
  /* Line name, then "Archived" (SS-264), as service lines */
  .line-name {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-8);
  }

  /* Page shell detail at full page width, as list pages; detail-with-panel
     for assembly, as service detail. Page gives scroll container and page
     background. */
  .inv-body {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    width: 100%;
    padding: var(--layout-page-padding) var(--layout-page-gutter);
  }
  .inv-top,
  .inv-main {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    min-width: 0;
  }
  /* Header and Banners over main column; panel top = first card top */
  .with-panel {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--layout-side-panel-width);
    grid-template-areas:
      "top ."
      "main panel";
    align-items: start;
  }
  .with-panel .inv-top {
    grid-area: top;
  }
  .with-panel .inv-main {
    grid-area: main;
  }
  /* Fieldset only groups inputs; it has no look of its own. */
  fieldset.inv-main {
    margin: 0;
    padding: 0;
    border: 0;
  }
  /* Contents beside panel: 6 fixed columns (632) + name of md column width
     (160): sidebar 240 + gutters 32 + scrollbar 12 + 792 + gap 16 + panel
     280 = 1372. Narrower window: Price panel goes under Contents,
     right-aligned. */
  @media (max-width: 1379px) {
    .with-panel {
      grid-template-columns: minmax(0, 1fr);
      grid-template-areas:
        "top"
        "main"
        "panel";
    }
    .with-panel .price-panel {
      justify-self: end;
      width: var(--layout-side-panel-width);
    }
    /* SKU column at width 0 and hidden, so Name gets its width. Column
       stays in table, so colspans stay correct. Item picker hint shows SKU. */
    .with-panel .contents-table .col-sku {
      width: 0;
      padding: 0;
      overflow: hidden;
      white-space: nowrap;
      visibility: hidden;
    }
  }

  /* Form grid layout=row: stacked fields side by side */
  .form-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-12);
  }
  .form-row + .form-row {
    margin-top: var(--space-12);
  }
  /* Fields grow up to 2 field widths (fill: 3), so a short row on a wide
     page leaves space at its end instead of one very wide field */
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    flex: 1 1 var(--table-col-md-width);
    min-width: 0;
    max-width: calc(2 * var(--field-width));
  }
  .field-fill {
    flex: 2 1 var(--field-width);
    max-width: calc(3 * var(--field-width));
  }
  .field-type {
    flex: 0 0 var(--table-col-md-width);
  }
  .field-hug {
    flex: 0 0 auto;
  }
  .field .form-input {
    width: 100%;
  }
  .field-hug .qty-input {
    width: var(--field-qty-width);
  }

  /* Text field state=read-only with type pill, centred */
  .read-only-field {
    display: flex;
    align-items: center;
    justify-content: center;
    height: var(--control-height-md);
    box-sizing: border-box;
    padding: 0 var(--space-12);
    background: var(--surface-muted);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-md);
  }

  /* Number field with prefix "$" */
  .money-field {
    position: relative;
  }
  .money-prefix {
    position: absolute;
    top: 50%;
    left: var(--space-12);
    transform: translateY(-50%);
    font-size: var(--text-sm);
    color: var(--text-muted);
    pointer-events: none;
  }
  .money-field .form-input {
    padding-left: calc(var(--space-12) + var(--space-12));
  }

  .qty-input {
    text-align: right;
  }

  .stock-actions {
    display: flex;
    gap: var(--space-8);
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
  .price-panel .field {
    flex: none;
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

  /* Divider (N8) */
  hr {
    width: 100%;
    margin: 0;
    border: none;
    border-top: var(--border-width) solid var(--border-color);
  }
</style>
