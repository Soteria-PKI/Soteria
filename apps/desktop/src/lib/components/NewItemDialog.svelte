<script module lang="ts">
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Labour } from "$lib/types/Labour";

  /** Types that "New item…" of an order can create (no assemblies). */
  export type NewItemType = "item" | "box" | "labour";

  /** Record that dialog created, with its new id and 0 in stock. */
  export type CreatedRecord =
    | { type: "item"; record: Item }
    | { type: "box"; record: ItemBox }
    | { type: "labour"; record: Labour };
</script>

<script lang="ts">
  // "New item…" of add line of SO and PO pages (SS-265): creates an item,
  // box or labour and gives it to page, which adds a line of it. On a PO,
  // new item or box gets a link to PO vendor with cost of dialog.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import {
    type FormField,
    NUMBER_ERROR,
    type NumberField,
    TYPE_LABEL,
  } from "$lib/inventory";
  import type { OrderRecord } from "$lib/types/OrderRecord";
  import type { OrderVendorLink } from "$lib/types/OrderVendorLink";
  import Banner from "./Banner.svelte";
  import Dialog from "./Dialog.svelte";
  import {
    checkSku,
    emptyValues,
    formErrors,
    type InventoryValues,
    SKU_IN_USE,
    toBox,
    toItem,
    toLabour,
  } from "./InventoryForm.svelte";
  import Select, { type SelectOption } from "./Select.svelte";

  let {
    types,
    items = [],
    vendor = null,
    oncreated,
    oncancel,
  }: {
    /** Choices of Type Select; first one is picked at start. */
    types: NewItemType[];
    /** Choices of "Item inside" of a box. */
    items?: Item[];
    /** Vendor of PO: new item or box gets a link to it. */
    vendor?: { id: number; name: string } | null;
    oncreated: (created: CreatedRecord) => void;
    oncancel: () => void;
  } = $props();

  /** Type of Type Select; null until user picks one. */
  let picked = $state<NewItemType | null>(null);
  const type = $derived(picked ?? types[0]);
  let values = $state<InventoryValues>(emptyValues());
  let busy = $state(false);
  let saveError = $state<string | null>(null);
  let skuError = $state<string | null>(null);
  let touched = $state<FormField[]>([]);
  let badInputs = $state<string[]>([]);
  let body = $state<HTMLElement | null>(null);
  let nameInput = $state<HTMLInputElement | null>(null);

  onMount(() => nameInput?.focus());

  const errors = $derived(formErrors(type, values, "create"));
  const canCreate = $derived(
    !busy &&
      !skuError &&
      badInputs.length === 0 &&
      Object.keys(errors).length === 0,
  );

  const touch = (field: FormField) => {
    if (!touched.includes(field)) touched.push(field);
  };

  // WebKitGTK takes "12,50" in a number input, but its value reads as empty
  // (validity.badInput), as in InventoryForm.
  function recheck() {
    if (!body) return;
    const bad: string[] = [];
    body
      .querySelectorAll<HTMLInputElement>("input[data-number]")
      .forEach((input) => {
        if (input.validity.badInput) bad.push(input.dataset.number ?? "");
      });
    if (bad.join() !== badInputs.join()) badInputs = bad;
  }
  // Number inputs of another type come without an input event.
  $effect(() => {
    if (type) recheck();
  });

  // An error shows once its field was left or holds a value.
  function errorOf(field: FormField): string | undefined {
    if (field === "sku" && skuError) return skuError;
    if (badInputs.includes(field)) return NUMBER_ERROR[field as NumberField];
    const error = errors[field];
    if (!error) return undefined;
    const value = values[field];
    const filled =
      typeof value === "string"
        ? value.trim() !== ""
        : value !== null && value !== undefined;
    return touched.includes(field) || filled ? error : undefined;
  }

  const typeOptions = $derived<SelectOption[]>(
    types.map((t) => ({ value: t, label: TYPE_LABEL[t] })),
  );
  const itemOptions = $derived<SelectOption[]>(
    items.map((i) => ({
      value: i.id,
      label: i.name,
      hint: i.sku?.trim() || undefined,
    })),
  );
  const costLabel = $derived(
    vendor && type !== "labour" ? `Cost from ${vendor.name}` : "Cost",
  );

  /** SKU check when SKU field is left; a SKU typed since then drops it. */
  async function checkSkuFree() {
    const sku = values.sku;
    if (sku.trim() === "") return;
    try {
      await checkSku(sku, null, null);
    } catch (e) {
      const taken = e instanceof Error && e.message === SKU_IN_USE;
      if (taken && values.sku === sku) skuError = SKU_IN_USE;
    }
  }

  /** Record of dialog values, with id 0 until it is created. */
  function newRecord(): CreatedRecord {
    switch (type) {
      case "item":
        return { type, record: toItem(0, values) };
      case "box":
        return { type, record: toBox(0, values) };
      case "labour":
        return { type, record: toLabour(0, values) };
    }
  }

  async function create() {
    if (!canCreate) return;
    busy = true;
    saveError = null;
    try {
      const draft = newRecord();
      const record: OrderRecord =
        draft.type === "item"
          ? { item: draft.record }
          : draft.type === "box"
            ? { box: draft.record }
            : { labour: draft.record };
      const vendorLink: OrderVendorLink | null =
        vendor && type !== "labour"
          ? { vendorId: vendor.id, cost: draft.record.cost }
          : null;
      const id = await invoke<number>("create_inventory_for_order", {
        record,
        vendorLink,
      });
      draft.record.id = id;
      oncreated(draft);
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      if (text === SKU_IN_USE) skuError = text;
      else saveError = text;
    } finally {
      busy = false;
    }
  }

  // Enter in a field creates; Select (a button) keeps its own Enter.
  function submitOnEnter(e: KeyboardEvent) {
    if (
      e.key !== "Enter" ||
      !(e.target instanceof HTMLInputElement) ||
      !body?.contains(e.target)
    )
      return;
    e.preventDefault();
    recheck();
    create();
  }
</script>

<svelte:window onkeydown={submitOnEnter} />

{#snippet error(field: FormField)}
  {@const text = errorOf(field)}
  {#if text}
    <span class="help-text help-text-error">{text}</span>
  {/if}
{/snippet}

{#snippet moneyField(field: "price" | "cost", label: string)}
  <div class="field" onfocusout={() => touch(field)}>
    <label class="input-label" for="new-item-{field}">{label}</label>
    <div class="money-field">
      <span class="money-prefix">$</span>
      <input
        id="new-item-{field}"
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

{#snippet wholeField(field: "containedQuantity" | "duration", label: string)}
  <div class="field" onfocusout={() => touch(field)}>
    <label class="input-label" for="new-item-{field}">{label}</label>
    <input
      id="new-item-{field}"
      class="form-input qty-input"
      type="number"
      min="1"
      step="1"
      aria-invalid={!!errorOf(field)}
      data-number={field}
      bind:value={values[field]}
    />
    {@render error(field)}
  </div>
{/snippet}

<Dialog
  title="New item"
  confirmLabel={busy ? "Saving…" : "Create and add"}
  confirmDisabled={!canCreate}
  {busy}
  onconfirm={create}
  {oncancel}
>
  <div
    class="new-item"
    bind:this={body}
    oninput={recheck}
    onchange={recheck}
    onfocusout={recheck}
  >
    {#if saveError}
      <Banner tone="error"><p>{saveError}</p></Banner>
    {/if}
    <div class="field">
      <label class="input-label" for="new-item-type">Type</label>
      <Select
        id="new-item-type"
        options={typeOptions}
        value={type}
        disabled={busy}
        onchange={(t) => (picked = t as NewItemType)}
      />
    </div>
    <div class="field" onfocusout={() => touch("name")}>
      <label class="input-label" for="new-item-name">Name</label>
      <input
        id="new-item-name"
        class="form-input"
        aria-invalid={!!errorOf("name")}
        bind:this={nameInput}
        bind:value={values.name}
      />
      {@render error("name")}
    </div>
    <div class="field" onfocusout={() => touch("sku")}>
      <label class="input-label" for="new-item-sku">SKU</label>
      <input
        id="new-item-sku"
        class="form-input"
        placeholder="Enter a SKU"
        aria-invalid={!!errorOf("sku")}
        bind:value={values.sku}
        oninput={() => (skuError = null)}
        onblur={checkSkuFree}
      />
      {@render error("sku")}
    </div>
    {@render moneyField("price", "Price")}
    {@render moneyField("cost", costLabel)}
    {#if type === "labour"}
      {@render wholeField("duration", "Duration (min)")}
    {:else if type === "box"}
      <div class="field" onfocusout={() => touch("containedItemId")}>
        <label class="input-label" for="new-item-contained">Item inside</label>
        <Select
          id="new-item-contained"
          options={itemOptions}
          placeholder="Choose an item"
          invalid={!!errorOf("containedItemId")}
          value={values.containedItemId}
          onchange={(v) =>
            (values.containedItemId = v === null ? null : Number(v))}
        />
        {@render error("containedItemId")}
      </div>
      {@render wholeField("containedQuantity", "Items per box")}
    {/if}
  </div>
</Dialog>

<style>
  /* Form fields stacked (C7), gap as Form grid rows */
  .new-item {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
  }
  .field .form-input {
    width: 100%;
  }
  .qty-input {
    text-align: right;
  }

  /* Number field with prefix "$", as InventoryForm */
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
</style>
