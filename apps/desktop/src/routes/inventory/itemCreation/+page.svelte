<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Assembly } from "$lib/types/Assembly";
  import type { Service } from "$lib/types/Service";
  import type { TaxClass } from "$lib/types/TaxClass";
  import type { Discount } from "$lib/types/Discount";
  import type { Vendor } from "$lib/types/Vendor";
  import type { Category } from "$lib/types/Category";
  import type { Employee } from "$lib/types/Employee";
  import type { Labour } from "$lib/types/Labour";

  //  What can be created 
  // A "union type": `kind` can only ever be one of these three(should be 4) words.
  type Kind = "single" | "box" | "service";

  const KINDS: { value: Kind; label: string }[] = [
    { value: "single", label: "Single item" },
    { value: "box", label: "Box" },
    { value: "service", label: "Service" },
  ];

  // Used in the title, the button and the success message.
  const NOUN: Record<Kind, string> = {
    single: "item",
    box: "box",
    service: "service",
  };
  const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

  // "Name (SKU)" for dropdown labels; just the name when there is no SKU(for service specifically).
  const describe = (name: string, sku: string | null) => (sku ? `${name} (${sku})` : name);

  //Form state 
  // $state makes a variable reactive: when it changes, the screen updates.
  // <number | null> = "a number, or nothing while the box is empty".
  let kind = $state<Kind>("single");

  // Shared by single items, boxes and services
  let name = $state("");

  // Single items and boxes
  let sku = $state("");
  let price = $state<number | null>(null);
  let cost = $state<number | null>(null);
  let discountId = $state<number | null>(null);
  let taxClassId = $state<number | null>(null);

  // Single items and boxes
  let quantity = $state<number | null>(null);
  let vendorId = $state<number | null>(null);

  // Boxes only
  let containedItemId = $state<number | null>(null);
  let containedQuantity = $state<number | null>(null);

  // Services only
  let description = $state("");
  let categoryId = $state<number | null>(null);
  let employeeId = $state<number | null>(null);
  let serviceItemId = $state<number | null>(null);
  let serviceAssemblyId = $state<number | null>(null);
  let serviceLabourId = $state<number | null>(null);

  //  What the current type shows 
  // $derived recalculates automatically whenever `kind` changes.
  const hasSku = $derived(kind !== "service");
  const hasPricing = $derived(kind !== "service");
  const hasStock = $derived(kind === "single" || kind === "box");

  //  Dropdown options (things from rust) 
  let vendors = $state<Vendor[]>([]);
  let taxClasses = $state<TaxClass[]>([]);
  let discounts = $state<Discount[]>([]);
  let items = $state<Item[]>([]);
  let assemblies = $state<Assembly[]>([]);
  let labours = $state<Labour[]>([]);
  let categories = $state<Category[]>([]);
  let employees = $state<Employee[]>([]);

  //  Page status 
  let loading = $state(true);
  let saving = $state(false);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  // Becomes true after a failed save so the missing fields turn red.
  let attempted = $state(false);

  // Helpers 
  // Number boxes give back a number, or null/undefined when empty.
  function toNumberOrNull(value: number | null | undefined): number | null {
    return typeof value === "number" && !Number.isNaN(value) ? value : null;
  }

  // invoke() only exists inside the Tauri window, not in a normal browser tab.
  function inTauri(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  //  Loading the dropdowns 
  onMount(async () => {
    if (!inTauri()) {
      error = "Open this page inside the Tauri window (deno task tauri dev) to load and save data.";
      loading = false;
      return;
    }
    try {
      const [v, t, d, i, a, l, c, e] = await Promise.all([
        invoke<Vendor[]>("read_vendor"),
        invoke<TaxClass[]>("read_tax_class"),
        invoke<Discount[]>("read_discount"),
        invoke<Item[]>("read_item"),
        invoke<Assembly[]>("read_assembly"),
        invoke<Labour[]>("read_labour"),
        invoke<Category[]>("read_category"),
        invoke<Employee[]>("read_employee"),
      ]);
      vendors = v;
      taxClasses = t;
      discounts = d;
      items = i;
      assemblies = a;
      labours = l;
      categories = c;
      employees = e;
    } catch (err) {
      error = "Could not load the dropdown lists: " + String(err);
    } finally {
      loading = false;
    }
  });

  // Actions 
  // Clears every field but keeps the chosen type, so you can add several in a row.
  function resetForm() {
    name = "";
    sku = "";
    price = null;
    cost = null;
    discountId = null;
    taxClassId = null;
    quantity = null;
    vendorId = null;
    containedItemId = null;
    containedQuantity = null;
    description = "";
    categoryId = null;
    employeeId = null;
    serviceItemId = null;
    serviceAssemblyId = null;
    serviceLabourId = null;
    attempted = false;
  }

  function clearForm() {
    resetForm();
    error = null;
    message = null;
  }

  // Runs when a different type is picked: old messages no longer apply.
  function onKindChange() {
    error = null;
    message = null;
    attempted = false;
  }

  function goBack() {
    history.back();
  }

  async function save(event: SubmitEvent) {
    // Stop the browser from reloading the page when the form is submitted.
    event.preventDefault();
    if (saving) return;

    error = null;
    message = null;

    if (!inTauri()) {
      error = "Saving only works inside the Tauri window (deno task tauri dev).";
      return;
    }

    //  Checks 
    const trimmedName = name.trim();
    if (trimmedName === "") {
      attempted = true;
      error = `${capitalize(NOUN[kind])} name is required.`;
      return;
    }

    const trimmedSku = sku.trim();
    if (hasSku && trimmedSku === "") {
      attempted = true;
      error = "SKU is required.";
      return;
    }

    const priceValue = toNumberOrNull(price);
    const costValue = toNumberOrNull(cost);
    if (hasPricing && ((priceValue ?? 0) < 0 || (costValue ?? 0) < 0)) {
      error = "Price and cost cannot be negative.";
      return;
    }

    // An empty quantity means it starts with 0 in stock.
    const quantityValue = toNumberOrNull(quantity) ?? 0;
    if (hasStock && (!Number.isInteger(quantityValue) || quantityValue < 0)) {
      error = "Quantity must be a whole number, 0 or more.";
      return;
    }

    const containedItem = toNumberOrNull(containedItemId);
    const containedQty = toNumberOrNull(containedQuantity);
    if (kind === "box") {
      if (containedItem === null) {
        attempted = true;
        error = "Choose the item that goes in the box.";
        return;
      }
      if (containedQty === null || !Number.isInteger(containedQty) || containedQty < 1) {
        attempted = true;
        error = "Items per box must be a whole number, 1 or more.";
        return;
      }
    }

    saving = true;
    try {
      //  Build the right object and call the right Rust command 
      // Each command takes one argument. Its name is the table name in
      // lowercase, which is why the box one is `itembox` (no underscore).
      // The id is ignored by Rust on create so id we send is a placeholder and doesn't matter.
      if (kind === "single") {
        const item: Item = {
          id: 0,
          sku: trimmedSku,
          name: trimmedName,
          cost: costValue,
          price: priceValue,
          quantity: quantityValue,
          discountId: toNumberOrNull(discountId),
          taxClassId: toNumberOrNull(taxClassId),
          vendorId: toNumberOrNull(vendorId),
        };
        await invoke("create_item", { item });
      } else if (kind === "box") {
        const itembox: ItemBox = {
          id: 0,
          sku: trimmedSku,
          name: trimmedName,
          cost: costValue,
          price: priceValue,
          quantity: quantityValue,
          containedItemId: containedItem,
          containedQuantity: containedQty,
          discountId: toNumberOrNull(discountId),
          taxClassId: toNumberOrNull(taxClassId),
          vendorId: toNumberOrNull(vendorId),
        };
        await invoke("create_item_box", { itembox });
      } else {
        const service: Service = {
          id: 0,
          name: trimmedName,
          description: description.trim() || null,
          categoryId: toNumberOrNull(categoryId),
          employeeId: toNumberOrNull(employeeId),
          itemId: toNumberOrNull(serviceItemId),
          assemblyId: toNumberOrNull(serviceAssemblyId),
          labourId: toNumberOrNull(serviceLabourId),
        };
        await invoke("create_service", { service });
      }

      message = `${capitalize(NOUN[kind])} "${trimmedName}" was created successfully.`;
      resetForm();
    } catch (e) {
      error = `Could not save the ${NOUN[kind]}: ` + String(e);
    } finally {
      saving = false;
    }
  }
</script>

<svelte:head>
  <title>Inventory - New {capitalize(NOUN[kind])}</title>
</svelte:head>

<section class="item-screen">
  <div class="table-toolbar">
    <button class="btn btn-primary" type="button" onclick={goBack}>← Back</button>
  </div>

  <div class="item-detail">
    <header class="item-detail__header">
      <h1>New {NOUN[kind]}</h1>
    </header>

    <form onsubmit={save}>
      <!--  Type and basics  -->
      <div class="data-table-container item-detail__card">
        <dl>
          <dt><label class="input-label" for="record-type">Type</label></dt>
          <dd>
            <select
              id="record-type"
              class="form-input"
              bind:value={kind}
              onchange={onKindChange}
            >
              {#each KINDS as k (k.value)}
                <option value={k.value}>{k.label}</option>
              {/each}
            </select>
          </dd>

          <dt><label class="input-label" for="record-name">Name *</label></dt>
          <dd>
            <input
              id="record-name"
              class="form-input"
              class:field-missing={attempted && name.trim() === ""}
              placeholder="Name"
              required
              bind:value={name}
            />
          </dd>

          {#if hasSku}
            <dt><label class="input-label" for="record-sku">SKU *</label></dt>
            <dd>
              <input
                id="record-sku"
                class="form-input"
                class:field-missing={attempted && sku.trim() === ""}
                placeholder="Required"
                required
                bind:value={sku}
              />
            </dd>
          {/if}

          {#if kind === "service"}
            <dt><label class="input-label" for="service-description">Description</label></dt>
            <dd>
              <input
                id="service-description"
                class="form-input"
                placeholder="Optional"
                bind:value={description}
              />
            </dd>
          {/if}
        </dl>
      </div>

      <!--  Pricing (single items and boxes)  -->
      {#if hasPricing}
        <div class="data-table-container item-detail__card">
          <h2 class="input-label item-detail__title">Pricing</h2>
          <dl>
            <dt><label class="input-label" for="record-price">Selling price</label></dt>
            <dd class="money-field">
              <span>$</span>
              <input
                id="record-price"
                class="form-input"
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                bind:value={price}
              />
            </dd>

            <dt><label class="input-label" for="record-cost">Cost</label></dt>
            <dd class="money-field">
              <span>$</span>
              <input
                id="record-cost"
                class="form-input"
                type="number"
                min="0"
                step="0.01"
                placeholder="0.00"
                bind:value={cost}
              />
            </dd>

            <dt><label class="input-label" for="record-discount">Discount</label></dt>
            <dd>
              <select id="record-discount" class="form-input" bind:value={discountId}>
                <option value={null}>—</option>
                {#each discounts as d (d.id)}
                  <option value={d.id}>
                    {d.discountType ?? "Discount"} ({d.amount ?? "—"})
                  </option>
                {/each}
              </select>
            </dd>

            <dt><label class="input-label" for="record-tax">Tax class</label></dt>
            <dd>
              <select id="record-tax" class="form-input" bind:value={taxClassId}>
                <option value={null}>—</option>
                {#each taxClasses as t (t.id)}
                  <option value={t.id}>{t.class}</option>
                {/each}
              </select>
            </dd>
          </dl>
        </div>
      {/if}

      <!--  What goes in the box (boxes only)  -->
      {#if kind === "box"}
        <div class="data-table-container item-detail__card">
          <h2 class="input-label item-detail__title">Box contents</h2>
          <dl>
            <dt><label class="input-label" for="box-item">Item inside *</label></dt>
            <dd>
              <select
                id="box-item"
                class="form-input"
                class:field-missing={attempted && containedItemId === null}
                bind:value={containedItemId}
              >
                <option value={null}>—</option>
                {#each items as i (i.id)}
                  <option value={i.id}>{describe(i.name, i.sku)}</option>
                {/each}
              </select>
            </dd>

            <dt><label class="input-label" for="box-qty">Items per box *</label></dt>
            <dd>
              <input
                id="box-qty"
                class="form-input"
                class:field-missing={attempted &&
                  (toNumberOrNull(containedQuantity) ?? 0) < 1}
                type="number"
                min="1"
                step="1"
                placeholder="1"
                bind:value={containedQuantity}
              />
            </dd>
          </dl>
        </div>
      {/if}

      <!--  Inventory (single items and boxes)  -->
      {#if hasStock}
        <div class="data-table-container item-detail__card">
          <h2 class="input-label item-detail__title">Inventory</h2>
          <dl>
            <dt><label class="input-label" for="record-qty">Starting quantity</label></dt>
            <dd>
              <input
                id="record-qty"
                class="form-input"
                type="number"
                min="0"
                step="1"
                placeholder="0"
                bind:value={quantity}
              />
            </dd>

            <dt><label class="input-label" for="record-vendor">Vendor</label></dt>
            <dd>
              <select id="record-vendor" class="form-input" bind:value={vendorId}>
                <option value={null}>—</option>
                {#each vendors as v (v.id)}
                  <option value={v.id}>{v.name}</option>
                {/each}
              </select>
            </dd>
          </dl>
        </div>
      {/if}

      <!--  What the service uses (services only)  -->
      {#if kind === "service"}
        <div class="data-table-container item-detail__card">
          <h2 class="input-label item-detail__title">Details</h2>
          <dl>
            <dt><label class="input-label" for="service-category">Category</label></dt>
            <dd>
              <select id="service-category" class="form-input" bind:value={categoryId}>
                <option value={null}>—</option>
                {#each categories as c (c.id)}
                  <option value={c.id}>{c.name}</option>
                {/each}
              </select>
            </dd>

            <dt><label class="input-label" for="service-employee">Employee</label></dt>
            <dd>
              <select id="service-employee" class="form-input" bind:value={employeeId}>
                <option value={null}>—</option>
                {#each employees as e (e.id)}
                  <option value={e.id}>{e.name} ({e.employeeNumber})</option>
                {/each}
              </select>
            </dd>

            <dt><label class="input-label" for="service-item">Item</label></dt>
            <dd>
              <select id="service-item" class="form-input" bind:value={serviceItemId}>
                <option value={null}>—</option>
                {#each items as i (i.id)}
                  <option value={i.id}>{describe(i.name, i.sku)}</option>
                {/each}
              </select>
            </dd>

            <dt><label class="input-label" for="service-assembly">Assembly</label></dt>
            <dd>
              <select id="service-assembly" class="form-input" bind:value={serviceAssemblyId}>
                <option value={null}>—</option>
                {#each assemblies as a (a.id)}
                  <option value={a.id}>{describe(a.name, a.sku)}</option>
                {/each}
              </select>
            </dd>

            <dt><label class="input-label" for="service-labour">Labour</label></dt>
            <dd>
              <select id="service-labour" class="form-input" bind:value={serviceLabourId}>
                <option value={null}>—</option>
                {#each labours as l (l.id)}
                  <option value={l.id}>{describe(l.name, l.sku)}</option>
                {/each}
              </select>
            </dd>
          </dl>
        </div>
      {/if}

      <!--  Status messages  -->
      {#if error}
        <p class="banner banner-error" role="alert">{error}</p>
      {/if}
      {#if message}
        <p class="banner banner-success" role="status">{message}</p>
      {/if}

      <!--  Buttons  -->
      <div class="item-detail__actions">
        <button
          type="button"
          class="btn btn-secondary"
          disabled={saving}
          onclick={clearForm}
        >
          Clear form
        </button>
        <button type="submit" class="btn btn-primary" disabled={saving || loading}>
          {saving ? "Saving…" : `Create ${NOUN[kind]}`}
        </button>
      </div>
    </form>
  </div>
</section>

<style>
  /* Tried to make it look like the service order page as much as possible */
  .item-screen {
    width: 100%;
    min-height: 100vh;
    box-sizing: border-box;
    background: var(--surface-subtle, #f1f5f9);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }
  .item-detail {
    box-sizing: border-box;
    width: 100%;
    max-width: 720px;
    margin: 0 auto;
    padding: 24px 16px;
  }
  .item-detail__header {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .item-detail__card {
    padding: 8px 16px;
    margin-bottom: 16px;
  }
  .item-detail__title {
    margin: 8px 0 4px;
  }
  .item-detail__actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    padding: 0 0 8px;
  }

  dl {
    display: grid;
    grid-template-columns: 140px 1fr;
    align-items: center;
    gap: 12px 24px;
    margin: 0;
    padding: 8px 0;
  }
  dt {
    margin: 0;
  }
  dd {
    margin: 0;
    min-width: 0;
  }
  dd :global(.form-input) {
    width: 100%;
  }

  /* "$" in front of a money input boxes */
  .money-field {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .money-field span {
    color: var(--text-muted, #64748b);
    font-size: var(--text-sm, 13px);
  }

  /* Success and error messages, in green and red respectively */
  .banner {
    margin: 0 0 12px;
    padding: 10px 12px;
    border-radius: var(--radius-md, 4px);
    font-size: var(--text-sm, 13px);
    font-weight: 600;
  }
  .banner-error {
    background: #fef2f2;
    color: var(--status-critical, #dc2626);
    border: 1px solid #fecaca;
  }
  .banner-success {
    background: #f0fdf4;
    color: var(--status-completed, #16a34a);
    border: 1px solid #bbf7d0;
  }

  .btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .field-missing,
  .field-missing:focus {
    border-color: #dc2626;
    background-color: #fef2f2;
    box-shadow: 0 0 0 2px #fee2e2;
  }
</style>