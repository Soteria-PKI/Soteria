<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import Banner from "$lib/components/Banner.svelte";
  import InventoryForm, {
    checkSku,
    emptyValues,
    type InventoryValues,
    isValid,
    SKU_IN_USE,
    toAssemblyInput,
    toBox,
    toItem,
    toLabour,
  } from "$lib/components/InventoryForm.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import {
    cleanTags,
    editPath,
    INVENTORY_TYPES,
    type InventoryType,
    newPath,
    tagOwner,
    typedTag,
    TYPE_LABEL,
  } from "$lib/inventory";
  import type { Discount } from "$lib/types/Discount";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Labour } from "$lib/types/Labour";
  import type { TagWithLinks } from "$lib/types/TagWithLinks";
  import type { TaxClass } from "$lib/types/TaxClass";

  // `?type=` picks form; an unknown or missing type gives an item.
  const type = $derived(
    INVENTORY_TYPES.find((t) => t === page.url.searchParams.get("type")) ??
      "item",
  );

  let values = $state<InventoryValues>(emptyValues());
  let items = $state<Item[]>([]);
  let taxClasses = $state<TaxClass[]>([]);
  let discounts = $state<Discount[]>([]);
  let tagOptions = $state<string[]>([]);
  /** Typed text of Tags field; Create adds it as a tag (`typedTag`). */
  let tagQuery = $state("");
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  let skuError = $state<string | null>(null);
  let badInputs = $state<string[]>([]);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function load() {
    try {
      let tags: TagWithLinks[];
      [items, taxClasses, discounts, tags] = await Promise.all([
        invoke<Item[]>("read_item"),
        invoke<TaxClass[]>("read_tax_class"),
        invoke<Discount[]>("read_discount"),
        invoke<TagWithLinks[]>("read_tags"),
      ]);
      tagOptions = tags.map((tag) => tag.name);
    } catch (e) {
      loadError = message(e);
    } finally {
      loading = false;
    }
  }
  load();

  const canCreate = $derived(
    !saving &&
      !skuError &&
      badInputs.length === 0 &&
      isValid(type, values, "create"),
  );

  // Type change keeps typed values; form shows fields of new type.
  const onTypeChange = (next: InventoryType) =>
    goto(newPath(next), {
      replaceState: true,
      keepFocus: true,
      noScroll: true,
    });

  /**
   * Id of a new record that a generic create gave no id for. Rust compares
   * SKUs as its uniqueness check does; highest id is newest record.
   */
  async function idBySku(kind: InventoryType, sku: string): Promise<number> {
    const id = await invoke<number | null>("inventory_id_by_sku", {
      kind,
      sku,
    });
    if (id === null)
      throw new Error("The record was created, but it was not found");
    return id;
  }

  async function createRecord(): Promise<number> {
    if (type === "assembly") {
      return invoke<number>("create_complete_assembly", {
        assembly: toAssemblyInput(0, values),
      });
    }
    await checkSku(values.sku, null, null);
    if (type === "item") {
      await invoke("create_item", { item: toItem(0, values) });
      return idBySku("item", values.sku);
    }
    if (type === "box") {
      const itembox: ItemBox = toBox(0, values);
      await invoke("create_item_box", { itembox });
      return idBySku("box", values.sku);
    }
    const labour: Labour = toLabour(0, values);
    await invoke("create_labour", { labour });
    return idBySku("labour", values.sku);
  }

  /**
   * Gives new record its tags. False when that fails: record exists, so edit
   * screen shows error.
   */
  async function saveTags(id: number): Promise<boolean> {
    const names = cleanTags(values.tags);
    if (names.length === 0) return true;
    try {
      await invoke("set_tags", { owner: tagOwner(type, id), names });
      return true;
    } catch (e) {
      console.error(e);
      return false;
    }
  }

  async function create() {
    if (!canCreate) return;
    const pendingTag = typedTag(tagQuery, tagOptions, values.tags);
    if (pendingTag !== null) {
      values.tags = [...values.tags, pendingTag];
      tagQuery = "";
    }
    saving = true;
    saveError = null;
    try {
      const id = await createRecord();
      const banner = (await saveTags(id)) ? "created" : "created-no-tags";
      // Back from new record skips this form, as it was sent.
      await goto(`${editPath(type, id)}?banner=${banner}`, {
        replaceState: true,
      });
    } catch (e) {
      const text = message(e);
      if (text === SKU_IN_USE) skuError = text;
      else saveError = text;
    } finally {
      saving = false;
    }
  }
</script>

{#snippet actions()}
  <button
    type="button"
    class="btn btn-danger"
    disabled={saving}
    onclick={() => goto("/inventory")}>Cancel</button
  >
  <button
    type="button"
    class="btn btn-success"
    disabled={!canCreate}
    onclick={create}>{saving ? "Saving…" : "Create"}</button
  >
{/snippet}

{#snippet header()}
  <PageHeader
    backHref="/inventory"
    backLabel="Back to inventory"
    title="New {TYPE_LABEL[type].toLowerCase()}"
    subtitle="Inventory"
    {actions}
  />
  {#if saveError}
    <Banner tone="error"><p>{saveError}</p></Banner>
  {/if}
{/snippet}

<section class="inventory-screen page-scroll">
  {#if loading || loadError}
    <div class="inventory-state">
      <PageHeader
        backHref="/inventory"
        backLabel="Back to inventory"
        showTitle={false}
      />
      {#if loadError}
        <Banner tone="error"><p>{loadError}</p></Banner>
      {:else}
        <p class="empty-state">Loading…</p>
      {/if}
    </div>
  {:else}
    <InventoryForm
      {type}
      bind:values
      mode="create"
      typeOptions={INVENTORY_TYPES}
      ontypechange={onTypeChange}
      {items}
      {taxClasses}
      {discounts}
      {tagOptions}
      bind:tagQuery
      bind:skuError
      bind:badInputs
      {header}
    />
  {/if}
</section>

<style>
  /* Page background, as SO edit and service detail; .page-scroll scrolls,
     InventoryForm gives page shell padding (full page width). */
  .inventory-screen {
    background: var(--bg-page);
  }
  .inventory-state {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    padding: var(--layout-page-padding) var(--layout-page-gutter);
  }
</style>
