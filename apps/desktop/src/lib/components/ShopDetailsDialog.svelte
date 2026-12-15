<script lang="ts">
  // "Shop details…" of SO Order tools row (SS-266): shop name and address
  // that quotes and invoices print. Empty values print nothing.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { ShopSettings } from "$lib/types/ShopSettings";
  import Banner from "./Banner.svelte";
  import Dialog from "./Dialog.svelte";

  let {
    onsaved,
    oncancel,
  }: {
    /** Values that Save stored; page prints them next time. */
    onsaved: (settings: ShopSettings) => void;
    oncancel: () => void;
  } = $props();

  let shopName = $state("");
  let address = $state("");
  // Save waits for current values, so it can not clear them by mistake.
  let loaded = $state(false);
  let busy = $state(false);
  let saveError = $state<string | null>(null);
  let nameInput = $state<HTMLInputElement | null>(null);

  onMount(async () => {
    try {
      const settings = await invoke<ShopSettings>("read_shop_settings");
      shopName = settings.shopName ?? "";
      address = settings.address ?? "";
      loaded = true;
      // Input is enabled only after next DOM update.
      await tick();
      nameInput?.focus();
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    }
  });

  async function save() {
    if (!loaded || busy) return;
    busy = true;
    saveError = null;
    const settings: ShopSettings = {
      shopName: shopName.trim() || null,
      address: address.trim() || null,
    };
    try {
      await invoke("update_shop_settings", { settings });
      onsaved(settings);
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog
  title="Shop details"
  confirmLabel={busy ? "Saving…" : "Save"}
  confirmDisabled={!loaded}
  {busy}
  onconfirm={save}
  {oncancel}
>
  <div class="shop-details">
    {#if saveError}
      <Banner tone="error"><p>{saveError}</p></Banner>
    {/if}
    <div class="field">
      <label class="input-label" for="shop-name">Shop name</label>
      <input
        id="shop-name"
        class="form-input"
        disabled={!loaded || busy}
        bind:this={nameInput}
        bind:value={shopName}
        onkeydown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            save();
          }
        }}
      />
    </div>
    <div class="field">
      <label class="input-label" for="shop-address">Address</label>
      <textarea
        id="shop-address"
        class="form-input field-area"
        rows="3"
        aria-describedby="shop-address-help"
        disabled={!loaded || busy}
        bind:value={address}
      ></textarea>
      <span id="shop-address-help" class="help-text"
        >Prints on quotes and invoices.</span
      >
    </div>
  </div>
</Dialog>

<style>
  /* Form fields stacked (C7), as NewItemDialog */
  .shop-details {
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
  /* Textarea (F4), as services/[id] */
  .field-area {
    height: auto;
    min-height: var(--field-textarea-height);
    padding: var(--space-8) var(--space-12);
    resize: vertical;
  }
</style>
