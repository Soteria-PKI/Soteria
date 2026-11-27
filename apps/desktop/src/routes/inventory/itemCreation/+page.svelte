<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  // Types

  type NewItem = {
    id: number; 
    sku: string | null;
    name: string;
    cost: number | null;
    price: number | null;
    quantity: number | null;
    discountId: number | null;
    taxClassId: number | null;
    vendorId: number | null;
  };

  //  Form state 
  
  let itemType = $state("single");
  let name = $state("");
  let quantity = $state<number | null>(null);
  let sku = $state("");
  let price = $state<number | null>(null);
  let discountId = $state<number | null>(null);
  let taxClassId = $state<number | null>(null);
  let cost = $state<number | null>(null);
  let vendorId = $state<number | null>(null);

  //  Page status 
  let saving = $state(false);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);

  //  Helpers 

  function toNumberOrNull(value: number | null | undefined): number | null {
    return typeof value === "number" && !Number.isNaN(value) ? value : null;
  }

  // for invoke() (checking if in a tauri browser)
  function inTauri(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  // checks for existing id
  async function idExists(command: string, id: number): Promise<boolean> {
    const rows = await invoke<{ id: number }[]>(command);
    return rows.some((row) => row.id === id);
  }

  function resetForm() {
    name = "";
    sku = "";
    quantity = null;
    price = null;
    cost = null;
    discountId = null;
    taxClassId = null;
    vendorId = null;
  }

  function cancel() {
    history.back();
  }

  //  Saving 
  async function save(event: SubmitEvent) {

    event.preventDefault();
    if (saving) return;

    error = null;
    message = null;

    if (!inTauri()) {
      error = "Saving only works inside the Tauri window (deno task tauri dev).";
      return;
    }

    const trimmedName = name.trim();
    if (trimmedName === "") {
      error = "Item name is required.";
      return;
    }

    const priceValue = toNumberOrNull(price);
    const costValue = toNumberOrNull(cost);
    const quantityValue = toNumberOrNull(quantity) ?? 0;
    const discount = toNumberOrNull(discountId);
    const taxClass = toNumberOrNull(taxClassId);
    const vendor = toNumberOrNull(vendorId);

    if ((priceValue ?? 0) < 0 || (costValue ?? 0) < 0) {
      error = "Price and cost cannot be negative.";
      return;
    }
    if (!Number.isInteger(quantityValue) || quantityValue < 0) {
      error = "Quantity must be a whole number, 0 or more.";
      return;
    }
    for (const id of [discount, taxClass, vendor]) {
      if (id !== null && (!Number.isInteger(id) || id < 1)) {
        error = "IDs must be whole numbers, 1 or more.";
        return;
      }
    }

    saving = true;
    try {
      // Check that each ID the user typed exists before saving.
      if (discount !== null && !(await idExists("read_discount", discount))) {
        error = `Discount ID ${discount} does not exist.`;
        return;
      }
      if (taxClass !== null && !(await idExists("read_tax_class", taxClass))) {
        error = `Tax class ID ${taxClass} does not exist.`;
        return;
      }
      if (vendor !== null && !(await idExists("read_vendor", vendor))) {
        error = `Vendor ID ${vendor} does not exist.`;
        return;
      }

      const item: NewItem = {
        id: 0,
        sku: sku.trim() || null, // empty SKU is saved as empty (null) for now(to change possibly ask Nico)
        name: trimmedName,
        cost: costValue,
        price: priceValue,
        quantity: quantityValue,
        discountId: discount,
        taxClassId: taxClass,
        vendorId: vendor,
      };

      // Rust's create_item takes one argument named `item`.
      await invoke("create_item", { item });

      message = `Item "${trimmedName}" was saved successfully.`;
      resetForm();
    } catch (e) {
      error = "Could not save the item: " + String(e);
    } finally {
      saving = false;
    }
  }
</script>

<svelte:head>
  <title>Inventory - New Item</title>
</svelte:head>

<div class="page">
  <main class="content">
    <form class="item-form" onsubmit={save}>
      <!--  Status messages  -->
      {#if error}
        <p class="banner error" role="alert">{error}</p>
      {/if}
      {#if message}
        <p class="banner success" role="status">{message}</p>
      {/if}

      <!--  Name and type  -->
      <div class="top-fields">
        <input
          class="description-input"
          placeholder="Description / Item name"
          aria-label="Item name"
          required
          bind:value={name}
        />

        <label class="type-field">
          <span>Type</span>
          <select bind:value={itemType}>
            <option value="single">Single</option>
          </select>
        </label>
      </div>

      <div class="form-grid">
        <!-- ===== Left column ===== -->
        <div class="left-column">
          <section class="panel">
            <h2>Add Inventory</h2>

            <div class="row">
              <label for="quantity">Add Qty.</label>
              <input
                id="quantity"
                type="number"
                min="0"
                step="1"
                bind:value={quantity}
              />
            </div>
          </section>

          <section class="panel">
            <h2>IDs</h2>

            <div class="system-id">
              <span>System ID</span>
              <span class="static">Generated when the item is saved</span>
            </div>

            <div class="row">
              <label for="sku">SKU</label>
              <input id="sku" placeholder="SKU (optional)" bind:value={sku} />
            </div>
          </section>
        </div>

        <!-- ===== Middle column ===== -->
        <div class="middle-column">
          <section class="panel">
            <h2>Pricing</h2>

            <div class="pricing-head">
              <span>NAME</span>
              <span>PRICE</span>
            </div>

            <div class="price-row">
              <strong>Default</strong>

              <span class="money">
                <span>$</span>
                <input
                  type="number"
                  min="0"
                  step="0.01"
                  placeholder="0.00"
                  aria-label="Selling price"
                  bind:value={price}
                />
              </span>
            </div>

            <div class="row compact">
              <label for="discount">Discount</label>
              <input
                id="discount"
                type="number"
                min="1"
                placeholder="Discount ID (optional)"
                bind:value={discountId}
              />
            </div>

            <div class="row compact">
              <label for="tax-class">Tax Class</label>
              <input
                id="tax-class"
                type="number"
                min="1"
                placeholder="Tax class ID (optional)"
                bind:value={taxClassId}
              />
            </div>
          </section>

          <section class="panel">
            <h2>Purchase Information</h2>

            <div class="row">
              <label for="cost">Cost</label>

              <span class="money padded">
                <span>$</span>
                <input
                  id="cost"
                  type="number"
                  min="0"
                  step="0.01"
                  placeholder="0.00"
                  bind:value={cost}
                />
              </span>
            </div>

            <div class="row">
              <label for="vendor">Vendor ID</label>
              <input
                id="vendor"
                type="number"
                min="1"
                placeholder="Vendor ID (optional)"
                bind:value={vendorId}
              />
            </div>
          </section>
        </div>
      </div>

      <!--  Buttons  -->
      <div class="form-actions">
        <button class="cancel-button" type="button" onclick={cancel}>Cancel</button>
        <button class="save-button" type="submit" disabled={saving}>
          {saving ? "Saving…" : "Save Item"}
        </button>
      </div>
    </form>
  </main>
</div>

<style>
  :global(body) {
    margin: 0;
    font-family: "Helvetica Neue", Arial, system-ui, sans-serif;
    font-size: 15px;
    color: #222;
    background: #fff;
  }

  /* Space for sidebar and top bar */
  .page {
    margin-left: 300px;
    margin-top: 100px;
  }

  /* Main content */
  .content {
    width: 100%;
    max-width: 1600px;
    padding: 0 22px 32px;
    box-sizing: border-box;
  }

  .save-button {
    border: none;
    padding: 0 20px;
    color: #fff;
    background: #367fca;
    font: inherit;
    cursor: pointer;
  }

  .save-button:disabled {
    background: #9db9d9;
    cursor: not-allowed;
  }

  /* Status messages */
  .banner {
    margin: 0 0 14px;
    padding: 10px 12px;
    border-radius: 3px;
  }

  .banner.error {
    background: #fdecea;
    color: #b00020;
    border: 1px solid #f5c2c0;
  }

  .banner.success {
    background: #e8f5e9;
    color: #1b5e20;
    border: 1px solid #b7dfb9;
  }

  /* Top fields */
  .top-fields {
    display: grid;
    grid-template-columns: 2fr auto;
    align-items: center;
    gap: 22px;
    margin-bottom: 14px;
  }

  .description-input {
    width: 100%;
    height: 42px;
    padding: 0 10px;
    border: 1px solid #aaa;
    font: inherit;
    font-size: 17px;
    box-sizing: border-box;
  }

  .type-field {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  .type-field select {
    min-width: 145px;
    height: 32px;
    padding: 2px 7px;
    border: 1px solid #aaa;
    background: #fff;
    font: inherit;
  }

  /* Columns */
  .form-grid {
    display: grid;
    grid-template-columns: 2fr 1fr 0.85fr;
    align-items: start;
    gap: 24px;
  }

  .left-column,
  .middle-column {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  /* Panels */
  .panel {
    border: 1px solid #d2d2d2;
    background: #fff;
  }

  .panel h2 {
    margin: 0;
    padding: 10px;
    background: #ddd;
    border-bottom: 2px solid #888;
    font-size: 17px;
    font-weight: 600;
  }

  /* Rows */
  .row {
    display: grid;
    grid-template-columns: 22% 1fr;
    min-height: 43px;
    border-bottom: 1px solid #ddd;
  }

  .row:last-child {
    border-bottom: none;
  }

  .row label {
    display: flex;
    align-items: center;
    padding: 8px;
    background: #f7f7f7;
    border-right: 1px solid #ddd;
  }

  .row > input {
    width: 100%;
    min-width: 0;
    padding: 8px;
    border: none;
    font: inherit;
    box-sizing: border-box;
  }

  input:focus,
  select:focus {
    outline: 2px solid #78afe8;
    outline-offset: -2px;
  }

  /* System ID */
  .system-id {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 42px;
    padding: 8px;
    border-bottom: 1px solid #ddd;
    background: #fafafa;
  }

  .static {
    color: #888;
    font-style: italic;
    text-align: right;
  }

  /* Pricing */
  .pricing-head,
  .price-row {
    display: grid;
    grid-template-columns: 1fr 1.2fr;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-bottom: 1px solid #ddd;
  }

  .pricing-head {
    color: #999;
    font-size: 13px;
  }

  .price-row strong {
    color: #555;
    font-size: 17px;
  }

  .money {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .money span {
    color: #888;
  }

  .money input {
    width: 100%;
    min-width: 0;
    padding: 7px 5px;
    border: 1px solid #ddd;
    font: inherit;
    text-align: right;
    box-sizing: border-box;
  }

  .money.padded {
    padding: 0 8px;
  }

  .compact {
    grid-template-columns: 36% 1fr;
  }

  /* Buttons */
  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 18px;
  }

  .form-actions button {
    min-height: 38px;
    padding: 0 16px;
    border-radius: 3px;
    font: inherit;
    cursor: pointer;
  }

  .cancel-button {
    border: 1px solid #bbb;
    background: #fff;
    color: #555;
  }

  .save-button {
    border: 1px solid #367fca;
    font-size: 15px;
  }

  @media (max-width: 1150px) {
    .form-grid {
      grid-template-columns: 1fr 1fr;
    }
  }
</style>