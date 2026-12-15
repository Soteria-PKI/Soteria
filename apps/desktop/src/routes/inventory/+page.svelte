<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import TagSelect from "$lib/components/TagSelect.svelte";
  import {
    assemblyDetails,
    boxDetails,
    countByTab,
    editPath,
    INVENTORY_TYPES,
    labourDetails,
    matchingRows,
    newPath,
    rowKey,
    rowsOfTab,
    sortRows,
    STOCK_TONE,
    stockStatus,
    TAB_LABEL,
    TAG_PILLS,
    tagsByRow,
    toRow,
    TYPE_LABEL,
    TYPE_TABS,
    TYPE_TONE,
    type InventoryRow,
    type InventoryType,
    type TypeTab,
  } from "$lib/inventory";
  import { formatMoney } from "$lib/services";
  import type { CompleteAssembly } from "$lib/types/CompleteAssembly";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { Labour } from "$lib/types/Labour";
  import type { TagWithLinks } from "$lib/types/TagWithLinks";

  let rows = $state<InventoryRow[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let search = $state("");
  let activeTab = $state<TypeTab>("all");
  let lowStockOnly = $state(false);
  let showArchived = $state(false);
  /** Names of all tags, for Tags filter. */
  let tagOptions = $state<string[]>([]);
  let pickedTags = $state<string[]>([]);
  // Edit screen opens list with "?deleted=<type>" after a Delete (SS-264).
  const deletedType = INVENTORY_TYPES.find(
    (type) => type === page.url.searchParams.get("deleted"),
  );
  let notice = $state<string | null>(
    deletedType ? `${TYPE_LABEL[deletedType]} deleted.` : null,
  );
  /** Error of a Restore. */
  let actionError = $state<string | null>(null);
  /** Key of row whose Restore runs. */
  let restoring = $state<string | null>(null);

  async function restore(row: InventoryRow) {
    if (restoring) return;
    restoring = row.key;
    actionError = null;
    notice = null;
    try {
      await invoke("restore_inventory", { kind: row.type, id: row.id });
      row.archived = false;
      notice = `${TYPE_LABEL[row.type]} restored.`;
    } catch (e) {
      actionError = e instanceof Error ? e.message : String(e);
    } finally {
      restoring = null;
    }
  }

  const list = (detail: string | null) => (detail === null ? [] : [detail]);

  onMount(async () => {
    try {
      const [items, boxes, labours, assemblies, tags] = await Promise.all([
        invoke<Item[]>("read_item"),
        invoke<ItemBox[]>("read_item_box"),
        invoke<Labour[]>("read_labour"),
        invoke<CompleteAssembly[]>("read_complete_assembly"),
        invoke<TagWithLinks[]>("read_tags"),
      ]);
      const itemNames = new Map(items.map((i) => [i.id, i.name]));
      const tagsOfRow = tagsByRow(tags);
      const tagsOf = (type: InventoryType, id: number) =>
        tagsOfRow.get(rowKey(type, id)) ?? [];
      tagOptions = tags.map((tag) => tag.name);
      rows = sortRows([
        ...items.map((i) => toRow("item", i, [], tagsOf("item", i.id))),
        ...boxes.map((b) =>
          toRow("box", b, list(boxDetails(b, itemNames)), tagsOf("box", b.id)),
        ),
        ...labours.map((l) =>
          toRow(
            "labour",
            l,
            list(labourDetails(l.duration)),
            tagsOf("labour", l.id),
          ),
        ),
        // Services use effective price: manual price, else sum of items
        ...assemblies.map((a) =>
          toRow(
            "assembly",
            { ...a.assembly, price: a.effectivePrice, cost: a.calculatedCost },
            assemblyDetails(a.items),
            tagsOf("assembly", a.assembly.id),
          ),
        ),
      ]);
    } catch (e) {
      console.error(e);
      error = "Could not load the inventory. Try again.";
    } finally {
      loading = false;
    }
  });

  // Tab counts show search matches (design-components 3.1), with Tags filter,
  // "Low stock only" and "Show archived" too.
  const matches = $derived(
    matchingRows(rows, search, lowStockOnly, pickedTags, showArchived),
  );
  const counts = $derived(countByTab(matches));
  const visible = $derived(rowsOfTab(matches, activeTab));

  const tabLabel = (tab: TypeTab) => (tab === "all" ? "All" : TAB_LABEL[tab]);

  const emptyText = $derived.by(() => {
    if (loading) return "Loading…";
    if (search.trim() !== "") return `No items match "${search.trim()}".`;
    if (pickedTags.length > 0) return "No items have the chosen tags.";
    if (lowStockOnly) return "No items are low on stock.";
    return "No items.";
  });
</script>

<section class="inventory-screen page-scroll">
  <div class="page-toolbar">
    <div class="search-input-wrapper">
      <span class="table-search-icon"><Icon name="search" size="sm" /></span>
      <input
        class="table-search-input"
        type="search"
        placeholder="Search items, SKU…"
        aria-label="Search items, SKU"
        bind:value={search}
      />
    </div>

    <div class="tag-filter">
      <TagSelect
        options={tagOptions}
        bind:value={pickedTags}
        placeholder="Tags"
        ariaLabel="Filter by tags"
      />
    </div>

    <div class="status-filter-bar">
      {#each TYPE_TABS as tab (tab)}
        {@const active = activeTab === tab}
        <button
          type="button"
          class={["filter-btn", { active }]}
          aria-pressed={active}
          onclick={() => (activeTab = tab)}
        >
          {tabLabel(tab)}
          {#if !loading}
            <span class={["count-chip", { "count-chip-accent": active }]}
              >{counts.get(tab) ?? 0}</span
            >
          {/if}
        </button>
      {/each}
    </div>

    <label class="switch-label">
      <input
        type="checkbox"
        class="switch"
        role="switch"
        bind:checked={lowStockOnly}
      />
      Low stock only
    </label>

    <label class="switch-label">
      <input
        type="checkbox"
        class="switch"
        role="switch"
        bind:checked={showArchived}
      />
      Show archived
    </label>

    <a class="btn btn-primary" href={newPath("item")}>New item</a>
  </div>

  {#if actionError}
    <div class="inventory-notice">
      <Banner tone="error"><p>{actionError}</p></Banner>
    </div>
  {:else if notice}
    <div class="inventory-notice">
      <Banner tone="success" ondismiss={() => (notice = null)}
        ><p>{notice}</p></Banner
      >
    </div>
  {/if}

  <div class="inventory-results data-table-container">
    <div class="table-scroll-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-md">Type</th>
            <th>Name</th>
            <th class="col-sku">SKU</th>
            <th class="col-money cell-money">Price</th>
            <th class="col-money cell-money">Cost</th>
            <th class="col-narrow">In stock</th>
            <th>Details</th>
            <th class="col-narrow"
              ><span class="visually-hidden">Action</span></th
            >
          </tr>
        </thead>

        <tbody>
          {#each visible as row (row.key)}
            {@const status = stockStatus(row)}
            <tr
              class={["row-clickable", { "row-muted": row.archived }]}
              tabindex="0"
              onclick={() => goto(editPath(row.type, row.id))}
              onkeydown={(e) => {
                // Enter on Edit link opens it by itself, not twice
                if (e.key === "Enter" && e.target === e.currentTarget)
                  goto(editPath(row.type, row.id));
              }}
            >
              <td>
                <span class="status-pill status-pill-{TYPE_TONE[row.type]}"
                  >{TYPE_LABEL[row.type]}</span
                >
              </td>
              <td>
                <span class="name-cell">
                  <span class="cell-primary-text">{row.name}</span>
                  {#if row.archived}
                    <span class="status-text status-text-awaiting"
                      >Archived</span
                    >
                  {/if}
                  {#each row.tags.slice(0, TAG_PILLS) as tag (tag)}
                    <span class="status-pill status-pill-neutral">{tag}</span>
                  {/each}
                  {#if row.tags.length > TAG_PILLS}
                    <span
                      class="cell-sub-text"
                      title={row.tags.slice(TAG_PILLS).join(", ")}
                      >+{row.tags.length - TAG_PILLS}</span
                    >
                  {/if}
                </span>
              </td>
              <td class="cell-muted">{row.sku ?? "—"}</td>
              <td class="cell-money">
                {#if row.price === null}
                  <span class="cell-sub-text">—</span>
                {:else}
                  {formatMoney(row.price)}
                {/if}
              </td>
              <td class="cell-money">
                {#if row.cost === null}
                  <span class="cell-sub-text">—</span>
                {:else}
                  {formatMoney(row.cost)}
                {/if}
              </td>
              <td>
                {#if row.quantity === null}
                  <span class="cell-sub-text">—</span>
                {:else if status}
                  <span class="status-text status-text-{STOCK_TONE[status]}"
                    >{row.quantity}</span
                  >
                {:else}
                  {row.quantity}
                {/if}
              </td>
              <td title={row.details.join("\n")}>
                {#if row.details.length === 0}
                  <span class="cell-sub-text">—</span>
                {:else}
                  {row.details[0]}
                  {#if row.details.length > 1}
                    <span class="cell-sub-text"
                      >+{row.details.length - 1} more</span
                    >
                  {/if}
                {/if}
              </td>
              <td class="col-action">
                {#if row.archived}
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    disabled={restoring !== null}
                    onclick={(e) => {
                      e.stopPropagation();
                      restore(row);
                    }}>Restore</button
                  >
                {:else}
                  <a
                    class="btn btn-secondary btn-sm"
                    href={editPath(row.type, row.id)}
                    onclick={(e) => e.stopPropagation()}>Edit</a
                  >
                {/if}
              </td>
            </tr>
          {:else}
            <tr class="state-row">
              <td colspan="8">
                {#if error}
                  <Banner tone="error">{error}</Banner>
                {:else}
                  <p class="empty-state">{emptyText}</p>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</section>

<style>
  /* List page preset: page-top toolbar, then full-width table */
  .inventory-screen {
    background: var(--bg-page);
  }

  .inventory-notice {
    margin: var(--layout-page-padding) var(--layout-page-gutter) 0;
  }

  .inventory-results {
    margin: var(--layout-page-padding) var(--layout-page-gutter);
    box-sizing: border-box;
  }

  /* Token widths; Name and Details share free width */
  .col-narrow {
    width: var(--table-col-narrow-width);
  }
  .col-sku {
    width: var(--table-col-sku-width);
  }
  .col-money {
    width: var(--table-col-money-width);
  }
  .col-md {
    width: var(--table-col-md-width);
  }
  .col-action {
    text-align: right;
  }

  .cell-muted {
    color: var(--text-muted);
  }

  /* Tags filter: one field width; picked tags wrap inside it */
  .tag-filter {
    width: var(--field-width);
  }

  /* Name, then its tag pills */
  .name-cell {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4) var(--space-8);
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    border: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  /* Empty state or load error alone in rows (G14) */
  .inventory-results .state-row:hover {
    background: none;
  }
  .inventory-results .state-row td {
    padding: var(--space-12);
    white-space: normal;
  }
</style>
