<script
  lang="ts"
  generics="I extends { id: number }, F extends { filteredCondition: (value: I, index: number, array: I[]) => value is I}"
>
  //Items is given an array of any type that contains an id
  // Filter is a nullable condition boolean : <List items = {}></List>
  // href (optional) builds the link each row navigates to when clicked
  // onDelete (optional) adds a Delete button at the end of each row
  // cells (optional) draws chosen columns with a snippet instead of the plain
  // value, e.g. cells={{ contents: contentsCell }}
  // rowClass (optional) gives each row a CSS class, e.g. a row-status-* tint
  // widths (optional) sets the width of chosen columns, e.g. { status: "150px" }
  // search + searchFields (optional) keep only rows that match (fuzzy search)
  // error (optional) shows a Banner alone in rows when no row is left
  // emptyText (optional) replaces "Nothing to see here!", e.g. "Loading…"
  import type { Snippet } from "svelte";
  import Banner from "$lib/components/Banner.svelte";
  import { fuzzyMatch, type SearchField } from "$lib/fuzzy";

  let {
    items,
    filter,
    href,
    onDelete,
    cells = {},
    rowClass,
    widths = {},
    search = "",
    searchFields,
    error,
    emptyText = "Nothing to see here!",
  }: {
    items: I[];
    filter: F[] | F;
    href?: (item: I) => string;
    onDelete?: (item: I) => void;
    cells?: Partial<Record<string, Snippet<[I]>>>;
    rowClass?: (item: I) => string | undefined;
    widths?: Partial<Record<string, string>>;
    search?: string;
    searchFields?: (item: I) => SearchField[];
    error?: string | null;
    emptyText?: string;
  } = $props();

  let properties: string[] = $derived(
    items.length > 0 ? Object.keys(items[0]) : [],
  );
  let filteredItems: I[] = $derived.by(() => {
    const filters = Array.isArray(filter) ? filter : [filter];
    const found = searchFields
      ? items.filter((item) => fuzzyMatch(search, searchFields(item)))
      : items;
    return filters.reduce<I[]>(
      (acc, f) => acc.filter(f.filteredCondition),
      found,
    );
  });

  const columnCount = $derived(
    Math.max(properties.length, 1) + (onDelete ? 1 : 0),
  );

  // "dateCreated" -> "date Created" (the table header CSS uppercases it)
  const label = (property: string) =>
    property.replace(/([a-z0-9])([A-Z])/g, "$1 $2");

  const valueOf = (item: I, property: string) =>
    item[property as keyof I] as unknown;
</script>

<div class="list-results data-table-container">
  <div class="table-scroll-wrap">
    <table class="data-table">
      {#if properties.length > 0}
        <thead>
          <tr>
            {#each properties as property}
              <th style:width={widths[property]}>{label(property)}</th>
            {/each}
            {#if onDelete}<th class="list-action"></th>{/if}
          </tr>
        </thead>
      {/if}

      <tbody>
        {#each filteredItems as item (item.id)}
          <tr class={rowClass?.(item) ?? ""}>
            {#each properties as property, i}
              {@const value = valueOf(item, property)}
              {@const cell = cells[property]}
              <td>
                {#if cell}
                  {@render cell(item)}
                {:else if value === null || value === undefined || value === ""}
                  <span class="cell-sub-text">—</span>
                {:else if i === 0 && href}
                  <a class="order-link" href={href(item)}>{String(value)}</a>
                {:else}
                  {String(value)}
                {/if}
              </td>
            {/each}
            {#if onDelete}
              <td class="list-action">
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  onclick={() => onDelete(item)}
                >
                  Delete
                </button>
              </td>
            {/if}
          </tr>
        {:else}
          <tr>
            <td colspan={columnCount} class="list-message">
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

<style>
  /* Same layout as purchase order list: full width, no horizontal scroll */
  .list-results {
    margin: var(--layout-page-padding) var(--layout-page-gutter);
    box-sizing: border-box;
  }
  .list-results :global(.table-scroll-wrap) {
    overflow-x: hidden;
  }
  .list-results :global(.data-table) {
    table-layout: fixed;
  }
  .list-results :global(.data-table th),
  .list-results :global(.data-table td) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Banner and empty text wrap; padding keeps Banner off row edges */
  .list-results .list-message {
    padding: var(--space-12);
    white-space: normal;
  }
  /* Delete button column, same width as PO page's remove column */
  .list-action {
    width: var(--table-col-narrow-width);
    text-align: right;
  }
</style>
