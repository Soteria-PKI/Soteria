<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import Banner from "$lib/components/Banner.svelte";
  import Dialog from "$lib/components/Dialog.svelte";
  import InventoryForm, {
    type AssemblyLine,
    checkSku,
    type InventoryValues,
    isValid,
    KITS_IN_STOCK,
    LINES_HELD,
    SKU_IN_USE,
    snapshot,
    STOCK_NOT_ZERO,
    toAssemblyInput,
    toBox,
    toItem,
    toLabour,
    toNewRecord,
    valuesOf,
  } from "$lib/components/InventoryForm.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import {
    cleanTags,
    editPath,
    INVENTORY_TYPES,
    type InventoryType,
    rowKey,
    tagOwner,
    tagsByRow,
    tagsSnapshot,
    typedTag,
    TYPE_LABEL,
  } from "$lib/inventory";
  import type { CompleteAssembly } from "$lib/types/CompleteAssembly";
  import type { Discount } from "$lib/types/Discount";
  import type { InventoryKey } from "$lib/types/InventoryKey";
  import type { InventoryUsage } from "$lib/types/InventoryUsage";
  import type { Item } from "$lib/types/Item";
  import type { KitChoice } from "$lib/types/KitChoice";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Labour } from "$lib/types/Labour";
  import type { TagWithLinks } from "$lib/types/TagWithLinks";
  import type { TaxClass } from "$lib/types/TaxClass";
  import type { Vendor } from "$lib/types/Vendor";

  /** Types a record can change to (labour never changes type). */
  const MOVABLE: InventoryType[] = ["item", "box", "assembly"];

  /** Record of edit route, as saved. */
  type Loaded = {
    type: InventoryType;
    id: number;
    name: string;
    sku: string | null;
    values: InventoryValues;
    usage: InventoryUsage;
    archived: boolean;
  };

  let loaded = $state<Loaded | null>(null);
  let draft = $state<InventoryValues | null>(null);
  /** Type in Type Select; another type than loaded one saves a type change. */
  let chosenType = $state<InventoryType>("item");
  let items = $state<Item[]>([]);
  let vendors = $state<Vendor[]>([]);
  let taxClasses = $state<TaxClass[]>([]);
  let discounts = $state<Discount[]>([]);
  /** Names of all tags, for Tags field. */
  let tagOptions = $state<string[]>([]);
  /** Typed text of Tags field; Save adds it as a tag (`typedTag`). */
  let tagQuery = $state("");
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  /** Error of stock read after a kit move; old stock shows until Reload works. */
  let reloadError = $state<string | null>(null);
  let skuError = $state<string | null>(null);
  let badInputs = $state<string[]>([]);
  /** New form at each show: number inputs drop text that is not a number. */
  let shown = $state(0);
  let notice = $state<string | null>(null);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  const linesOf = (complete: CompleteAssembly): AssemblyLine[] =>
    complete.items.map(({ item, quantity }) => ({
      itemId: item.id,
      name: item.name,
      sku: item.sku,
      price: item.price,
      cost: item.cost,
      quantity,
    }));

  /** Reads one record of a type; null when it does not exist. */
  async function readRecord(
    type: InventoryType,
    id: number,
  ): Promise<{
    name: string;
    sku: string | null;
    archived: boolean;
    values: InventoryValues;
  } | null> {
    if (type === "assembly") {
      const found = await invoke<CompleteAssembly | null>(
        "read_one_complete_assembly",
        { id },
      );
      return (
        found && {
          ...found.assembly,
          archived: found.assembly.archived ?? false,
          values: valuesOf(found.assembly, linesOf(found)),
        }
      );
    }
    const command =
      type === "item"
        ? "read_one_item"
        : type === "box"
          ? "read_one_item_box"
          : "read_one_labour";
    const found = await invoke<Item | ItemBox | Labour | null>(command, { id });
    return (
      found && {
        name: found.name,
        sku: found.sku,
        archived: found.archived ?? false,
        values: valuesOf(found),
      }
    );
  }

  /** Reads record, its usage and tags, and form options. */
  async function read(type: InventoryType, id: number): Promise<Loaded | null> {
    const [record, usage, tags] = await Promise.all([
      readRecord(type, id),
      invoke<InventoryUsage>("read_inventory_usage", { kind: type, id }),
      invoke<TagWithLinks[]>("read_tags"),
      invoke<Item[]>("read_item").then((r) => (items = r)),
      invoke<Vendor[]>("read_vendor").then((r) => (vendors = r)),
      invoke<TaxClass[]>("read_tax_class").then((r) => (taxClasses = r)),
      invoke<Discount[]>("read_discount").then((r) => (discounts = r)),
    ]);
    tagOptions = tags.map((tag) => tag.name);
    if (!record) return null;
    return {
      type,
      id,
      name: record.name,
      sku: record.sku,
      values: {
        ...record.values,
        tags: tagsByRow(tags).get(rowKey(type, id)) ?? [],
      },
      usage,
      archived: record.archived,
    };
  }

  function show(found: Loaded) {
    loaded = found;
    draft = {
      ...found.values,
      lines: found.values.lines.map((l) => ({ ...l })),
      tags: [...found.values.tags],
    };
    chosenType = found.type;
    tagQuery = "";
    skuError = null;
    badInputs = [];
    shown++;
  }

  async function load(rawType: string, rawId: string, banner: string | null) {
    loading = true;
    loadError = null;
    saveError = null;
    reloadError = null;
    moveNotice = null;
    loaded = null;
    draft = null;
    const type = INVENTORY_TYPES.find((t) => t === rawType);
    const id = Number(rawId);
    try {
      const found = type && Number.isInteger(id) ? await read(type, id) : null;
      if (!found) {
        loadError = `${type ? TYPE_LABEL[type] : "Record"} not found.`;
        return;
      }
      show(found);
      // "-no-tags": record was saved, its tags were not.
      const done = banner?.replace(/-no-tags$/, "");
      notice = null;
      if (done === "created" || done === "saved") {
        if (done === banner) notice = `${TYPE_LABEL[found.type]} ${done}.`;
        else saveError = tagsNotSaved(found.type, done);
      }
    } catch (e) {
      loadError = message(e);
    } finally {
      loading = false;
    }
  }

  // Runs again only when route changes: load reads no state before its first
  // await.
  $effect(() => {
    load(
      page.params.type ?? "",
      page.params.id ?? "",
      page.url.searchParams.get("banner"),
    );
  });

  const inUse = $derived(
    !!loaded &&
      (loaded.usage.services > 0 ||
        loaded.usage.serviceVersions > 0 ||
        loaded.usage.serviceOrders > 0 ||
        loaded.usage.purchaseOrders > 0 ||
        loaded.usage.boxes > 0 ||
        loaded.usage.assemblies > 0 ||
        loaded.usage.sales > 0),
  );
  const typeOptions = $derived(
    loaded && loaded.type !== "labour" && !inUse && !loaded.archived
      ? MOVABLE
      : null,
  );
  // A type change needs saved stock 0 (Rust refuses it otherwise).
  const typeLocked = $derived(
    typeOptions && (loaded?.values.quantity ?? 0) !== 0 ? STOCK_NOT_ZERO : null,
  );
  // Saved kit stock; a typed "In stock" counts only after Save.
  const kitStock = $derived(
    loaded?.type === "assembly" ? (loaded.values.quantity ?? 0) : 0,
  );
  const ordersHold = $derived(
    !!loaded &&
      loaded.type === "assembly" &&
      loaded.usage.ordersHoldingStock > 0,
  );
  // Kits in stock and kits that "En cours" orders hold were built from
  // current lines, so lines can not change.
  const linesLocked = $derived(kitStock > 0 || ordersHold);

  const plural = (count: number, word: string) =>
    `${count} ${word}${count === 1 ? "" : "s"}`;
  // "Used in 2 services and 3 service orders."
  const usedIn = $derived.by(() => {
    if (!loaded) return null;
    const parts = [
      loaded.usage.services > 0 ? plural(loaded.usage.services, "service") : "",
      loaded.usage.serviceOrders > 0
        ? plural(loaded.usage.serviceOrders, "service order")
        : "",
    ].filter((part) => part !== "");
    return parts.length === 0 ? null : `Used in ${parts.join(" and ")}.`;
  });

  // Vendor links of saved item or box; a type change between item and box
  // moves them, a change to assembly drops them (Rust).
  const vendorLinks = $derived(
    loaded && (loaded.type === "item" || loaded.type === "box")
      ? { kind: loaded.type, id: loaded.id }
      : null,
  );

  const typeChanged = $derived(!!loaded && chosenType !== loaded.type);
  const pendingTag = $derived(
    draft ? typedTag(tagQuery, tagOptions, draft.tags) : null,
  );
  // Text that is not a number counts as a change, so Cancel can drop it
  // while Save stays disabled.
  const dirty = $derived(
    !!loaded &&
      !!draft &&
      (typeChanged ||
        pendingTag !== null ||
        badInputs.length > 0 ||
        snapshot(chosenType, draft) !== snapshot(chosenType, loaded.values)),
  );
  // After a failed reload, form shows old stock: a save would write it back.
  const canSave = $derived(
    !saving &&
      !reloadError &&
      dirty &&
      !skuError &&
      badInputs.length === 0 &&
      !!draft &&
      isValid(chosenType, draft, "edit"),
  );

  const subtitle = $derived(
    loaded
      ? `${TYPE_LABEL[loaded.type]} #${loaded.id}${loaded.sku?.trim() ? ` · ${loaded.sku.trim()}` : ""}`
      : "",
  );

  const tagsNotSaved = (type: InventoryType, done: "created" | "saved") =>
    `${TYPE_LABEL[type]} ${done}, but its tags were not saved. Add them again, then save.`;

  /**
   * Gives a saved record tags of form, if they changed. False when that
   * fails: record stays saved, so page shows tagsNotSaved.
   */
  async function saveTags(
    type: InventoryType,
    id: number,
    current: Loaded,
    values: InventoryValues,
  ): Promise<boolean> {
    if (tagsSnapshot(values.tags) === tagsSnapshot(current.values.tags)) {
      return true;
    }
    try {
      await invoke("set_tags", {
        owner: tagOwner(type, id),
        names: cleanTags(values.tags),
      });
      return true;
    } catch (e) {
      console.error(e);
      return false;
    }
  }

  async function saveRecord(current: Loaded, values: InventoryValues) {
    const { type, id } = current;
    if (chosenType !== type) {
      // Type change moves saved tags; changed tags are set on new record.
      const key = await invoke<InventoryKey>("change_inventory_type", {
        kind: type,
        id,
        record: toNewRecord(chosenType, values),
      });
      const banner = (await saveTags(key.kind, key.id, current, values))
        ? "saved"
        : "saved-no-tags";
      await goto(`${editPath(key.kind, key.id)}?banner=${banner}`, {
        replaceState: true,
      });
      return;
    }
    if (type === "assembly") {
      await invoke("update_complete_assembly", {
        assembly: toAssemblyInput(id, values),
      });
    } else {
      await checkSku(values.sku, type, id);
      if (type === "item") {
        await invoke("update_item", { with: toItem(id, values) });
      } else if (type === "box") {
        await invoke("update_box", { itemBox: toBox(id, values) });
      } else {
        await invoke("update_labour", { with: toLabour(id, values) });
      }
    }
    const tagsSaved = await saveTags(type, id, current, values);
    const found = await read(type, id);
    if (!found) throw new Error(`${TYPE_LABEL[type]} not found.`);
    show(found);
    if (tagsSaved) notice = `${TYPE_LABEL[type]} saved.`;
    else saveError = tagsNotSaved(type, "saved");
  }

  async function save() {
    if (!loaded || !draft || !canSave) return;
    if (pendingTag !== null) {
      draft.tags = [...draft.tags, pendingTag];
      tagQuery = "";
    }
    saving = true;
    saveError = null;
    notice = null;
    try {
      await saveRecord(loaded, draft);
    } catch (e) {
      const text = message(e);
      if (text === SKU_IN_USE) skuError = text;
      else saveError = text;
    } finally {
      saving = false;
    }
  }

  // Drops changes; with none, goes back to list.
  function cancel() {
    if (loaded && dirty) {
      show(loaded);
      saveError = null;
    } else {
      goto("/inventory");
    }
  }

  // ---- Build and Unbuild of kits (SS-258) ----

  type KitMove = "build" | "unbuild";
  /** One recipe item: `perKit` for each kit, `stock` now. */
  type KitPart = { itemId: number; name: string; perKit: number; stock: number };

  let kitMove = $state<KitMove | null>(null);
  let moveQuantity = $state<number | null>(1);
  let moving = $state(false);
  let moveError = $state<string | null>(null);
  /** Done message of last move, shown once screen has read new stock. */
  let moveNotice: string | null = null;

  // Saved lines: Build and Unbuild are off while form has changes.
  const kitParts = $derived<KitPart[]>(
    loaded?.type === "assembly"
      ? loaded.values.lines.map((line) => ({
          itemId: line.itemId,
          name: line.name,
          perKit: line.quantity ?? 1,
          stock: items.find((i) => i.id === line.itemId)?.quantity ?? 0,
        }))
      : [],
  );
  const moveValid = $derived(
    moveQuantity !== null && Number.isInteger(moveQuantity) && moveQuantity >= 1,
  );
  const kits = $derived(moveValid ? (moveQuantity ?? 0) : 0);
  const shortParts = $derived(
    kitMove === "build" ? kitParts.filter((p) => p.perKit * kits > p.stock) : [],
  );
  const aboveStock = $derived(kitMove === "unbuild" && kits > kitStock);
  const canMove = $derived(
    !moving &&
      moveValid &&
      (kitMove === "unbuild"
        ? !aboveStock
        : kitParts.length > 0 && shortParts.length === 0),
  );

  function openMove(move: KitMove) {
    kitMove = move;
    moveQuantity = 1;
    moveError = null;
  }

  async function moveKits() {
    if (!loaded || !kitMove || !canMove || reloadError) return;
    const move = kitMove;
    const count = kits;
    moving = true;
    moveError = null;
    try {
      await invoke<number>(
        move === "build" ? "build_assembly" : "unbuild_assembly",
        { id: loaded.id, quantity: count },
      );
    } catch (e) {
      moveError = message(e);
      // Refused: stock changed since screen read it, so read it again.
      await reloadStock();
      moving = false;
      return;
    }
    moveNotice = `${plural(count, "kit")} ${move === "build" ? "built" : "unbuilt"}.`;
    await reloadStock();
    moving = false;
  }

  /**
   * Reads assembly and item stock again. Works: closes dialog of a done move
   * and shows its message. Fails: Reload Banner, moves and Save stay off.
   */
  async function reloadStock() {
    if (!loaded) return;
    const { id } = loaded;
    try {
      const found = await read("assembly", id);
      if (!found) throw new Error("Assembly not found.");
      show(found);
      reloadError = null;
    } catch (e) {
      reloadError = message(e);
      return;
    }
    if (moveNotice) {
      kitMove = null;
      notice = moveNotice;
      moveNotice = null;
      saveError = null;
    }
  }

  async function retryReload() {
    if (moving) return;
    moving = true;
    await reloadStock();
    moving = false;
  }

  // ---- Archive, Restore and Delete (SS-264) ----

  type RecordAction = "archive" | "delete";

  /** Open dialog. */
  let confirming = $state<RecordAction | null>(null);
  let acting = $state(false);
  /** Refusal of Rust, shown in open dialog. */
  let actionError = $state<string | null>(null);

  // Saved stock: kits of an assembly need a choice, other stock stays.
  const savedStock = $derived(loaded?.values.quantity ?? 0);

  function openConfirm(action: RecordAction) {
    confirming = action;
    actionError = null;
  }

  /**
   * Runs `work`, then reads record again and shows `done` message. A refusal
   * shows in open dialog, or under header for Restore.
   */
  async function act(work: () => Promise<unknown>, done: string) {
    if (!loaded || acting) return;
    const { type, id } = loaded;
    acting = true;
    actionError = null;
    saveError = null;
    notice = null;
    try {
      await work();
    } catch (e) {
      if (confirming) actionError = message(e);
      else saveError = message(e);
      // Refused: kit stock can have changed, so dialog reads it again.
      if (type === "assembly") await reloadStock();
      acting = false;
      return;
    }
    confirming = null;
    try {
      const found = await read(type, id);
      if (!found) throw new Error(`${TYPE_LABEL[type]} not found.`);
      show(found);
      notice = `${TYPE_LABEL[type]} ${done}.`;
    } catch (e) {
      saveError = message(e);
    } finally {
      acting = false;
    }
  }

  function archive(kitChoice: KitChoice | null) {
    if (!loaded) return;
    const { type, id } = loaded;
    act(
      () => invoke("archive_inventory", { kind: type, id, kitChoice }),
      "archived",
    );
  }

  function restore() {
    if (!loaded) return;
    const { type, id } = loaded;
    act(() => invoke("restore_inventory", { kind: type, id }), "restored");
  }

  async function remove(kitChoice: KitChoice | null) {
    if (!loaded || acting) return;
    const { type, id } = loaded;
    acting = true;
    actionError = null;
    try {
      await invoke("delete_inventory", { kind: type, id, kitChoice });
    } catch (e) {
      actionError = message(e);
      if (type === "assembly") await reloadStock();
      acting = false;
      return;
    }
    // Back must not open deleted record.
    await goto(`/inventory?deleted=${type}`, { replaceState: true });
  }

  // Dialog runs this action with a kit choice.
  const confirmAction = (kitChoice: KitChoice | null) =>
    confirming === "delete" ? remove(kitChoice) : archive(kitChoice);
</script>

{#snippet actions()}
  <!-- Delete only while nothing uses record (Rust refuses it otherwise) -->
  {#if !inUse}
    <button
      type="button"
      class="btn btn-danger"
      disabled={dirty || saving || acting}
      onclick={() => openConfirm("delete")}>Delete</button
    >
  {/if}
  {#if !loaded?.archived}
    <button
      type="button"
      class="btn btn-secondary"
      disabled={dirty || saving || acting}
      onclick={() => openConfirm("archive")}>Archive</button
    >
    <button
      type="button"
      class="btn btn-danger"
      disabled={saving}
      onclick={cancel}>Cancel</button
    >
    <button
      type="button"
      class="btn btn-success"
      disabled={!canSave}
      onclick={save}>{saving ? "Saving…" : "Save"}</button
    >
  {/if}
{/snippet}

{#snippet kitButtons()}
  <button
    type="button"
    class="btn btn-secondary"
    disabled={dirty || saving || !!reloadError}
    onclick={() => openMove("build")}>Build</button
  >
  <button
    type="button"
    class="btn btn-secondary"
    disabled={dirty || saving || !!reloadError || kitStock <= 0}
    onclick={() => openMove("unbuild")}>Unbuild</button
  >
{/snippet}

{#snippet header()}
  {#if loaded}
    <PageHeader
      backHref="/inventory"
      backLabel="Back to inventory"
      title={loaded.name}
      {subtitle}
      {actions}
    />
    {#if loaded.archived}
      <Banner tone="info" actionLabel="Restore" onaction={restore}
        ><p>This record is archived.</p></Banner
      >
    {/if}
  {/if}
  {#if reloadError && !kitMove}
    <Banner tone="error" actionLabel="Reload" onaction={retryReload}
      ><p>Could not read the stock again: {reloadError}</p></Banner
    >
  {/if}
  {#if saveError}
    <Banner tone="error"><p>{saveError}</p></Banner>
  {:else if notice}
    <Banner tone="success" ondismiss={() => (notice = null)}
      ><p>{notice}</p></Banner
    >
  {/if}
  {#if usedIn}
    <Banner tone="info"><p>{usedIn}</p></Banner>
  {/if}
  {#if kitStock > 0}
    <Banner tone="info"><p>{KITS_IN_STOCK}</p></Banner>
  {:else if ordersHold}
    <Banner tone="info"><p>{LINES_HELD}</p></Banner>
  {/if}
{/snippet}

<section class="inventory-screen page-scroll">
  {#if loading || loadError || !loaded || !draft}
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
    {#key shown}
      <InventoryForm
        type={chosenType}
        bind:values={draft}
        mode="edit"
        {typeOptions}
        {typeLocked}
        ontypechange={(next) => (chosenType = next)}
        selfItemId={loaded.type === "item" ? loaded.id : null}
        {linesLocked}
        {items}
        {vendors}
        {vendorLinks}
        {taxClasses}
        {discounts}
        {tagOptions}
        bind:tagQuery
        bind:skuError
        bind:badInputs
        {header}
        stockActions={loaded.type === "assembly" &&
        chosenType === "assembly" &&
        !loaded.archived
          ? kitButtons
          : undefined}
        stockHelp={dirty && loaded.type === "assembly"
          ? "Save your changes first."
          : null}
        readOnly={loaded.archived}
      />
    {/key}
  {/if}
</section>

{#if kitMove && loaded}
  <Dialog
    title="{kitMove === 'build' ? 'Build' : 'Unbuild'} {loaded.name}"
    confirmLabel={kitMove === "build" ? "Build" : "Unbuild"}
    confirmDisabled={!canMove || !!reloadError}
    busy={moving}
    onconfirm={moveKits}
    oncancel={() => (kitMove = null)}
  >
    <div class="kit-move">
      <div class="kit-field">
        <label class="input-label" for="kit-quantity"
          >{kitMove === "build" ? "Kits to build" : "Kits to unbuild"}</label
        >
        <input
          id="kit-quantity"
          class="form-input kit-quantity"
          type="number"
          min="1"
          step="1"
          aria-invalid={!moveValid || aboveStock}
          bind:value={moveQuantity}
          onkeydown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              moveKits();
            }
          }}
        />
        {#if aboveStock}
          <span class="help-text help-text-error"
            >Only {plural(kitStock, "kit")} in stock.</span
          >
        {/if}
      </div>
      {#if kitParts.length === 0}
        <!-- Unbuild of kits without items gives back nothing -->
        {#if kitMove === "build"}
          <p>Add items to this assembly before you build it.</p>
        {/if}
      {:else}
        <!-- Per item: qty per kit × kits = total · stock now -->
        <dl class="kv-rows kv-rows-boxed">
          {#each kitParts as part (part.itemId)}
            <div>
              <dt>{part.name}</dt>
              <dd class={{ "kit-short": shortParts.includes(part) }}>
                {part.perKit} × {kits} = {part.perKit * kits} · {part.stock} in
                stock
              </dd>
            </div>
          {/each}
        </dl>
      {/if}
      {#each shortParts as part (part.itemId)}
        <p class="help-text help-text-error">
          Not enough {part.name}: {part.stock} in stock, {part.perKit * kits} needed.
        </p>
      {/each}
      {#if (kitMove === "unbuild" || kitParts.length > 0) &&
        !aboveStock &&
        shortParts.length === 0}
        <p class="kv-note">
          Kits in stock after {kitMove}:
          {kitStock + (kitMove === "build" ? kits : -kits)}
        </p>
      {/if}
      {#if moveError}
        <Banner tone="error"><p>{moveError}</p></Banner>
      {/if}
      {#if reloadError}
        <Banner tone="error" actionLabel="Reload" onaction={retryReload}
          ><p>Could not read the stock again: {reloadError}</p></Banner
        >
      {/if}
    </div>
  </Dialog>
{/if}

{#if confirming && loaded}
  {@const verb = confirming === "delete" ? "Delete" : "Archive"}
  <!-- Kits in stock: unbuild or discard them first (Q36) -->
  {@const kitCount = loaded.type === "assembly" ? Math.max(savedStock, 0) : 0}
  {@const kitText = plural(kitCount, "kit")}
  <Dialog
    title="{verb} {loaded.name}?"
    tone="danger"
    confirmLabel={kitCount > 0 ? `Unbuild ${kitText} and ${confirming}` : verb}
    secondaryLabel={kitCount > 0
      ? `Discard ${kitText} and ${confirming}`
      : undefined}
    onsecondary={kitCount > 0 ? () => confirmAction("discard") : undefined}
    busy={acting}
    onconfirm={() => confirmAction(kitCount > 0 ? "unbuild" : null)}
    oncancel={() => (confirming = null)}
  >
    <div class="record-action">
      {#if kitCount > 0}
        <p>
          This assembly has {kitText} in stock. Unbuild them to put their items
          back in stock, or discard them.
        </p>
      {:else if confirming === "archive" && savedStock > 0}
        <p>{savedStock} in stock stay counted on this archived record.</p>
      {/if}
      {#if confirming === "delete"}
        <p>This can't be undone.</p>
      {/if}
      {#if actionError}
        <Banner tone="error"><p>{actionError}</p></Banner>
      {/if}
    </div>
  </Dialog>
{/if}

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

  /* Build and Unbuild dialog body */
  .kit-move {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }
  .kit-move p {
    margin: 0;
  }
  .kit-field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }
  .kit-quantity {
    width: var(--field-qty-width);
    text-align: right;
  }
  .kv-rows dd.kit-short {
    color: var(--status-critical);
  }

  /* Archive and Delete dialog body */
  .record-action {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }
  .record-action p {
    margin: 0;
  }
</style>
