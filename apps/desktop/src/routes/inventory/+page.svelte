<script lang="ts">
    import List from "../../helper/list.svelte";
    import type { Item } from "$lib/types/Item";
    import type { ItemBox } from "$lib/types/ItemBox";
    import type { Labour } from "$lib/types/Labour";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";

    //  The three kinds of thing in this list 
    type Kind = "Item" | "Box" | "Labour";
    // The order they appear in when sorted by type.
    const KINDS: Kind[] = ["Item", "Box", "Labour"];
    // Same colored pills as the status pills on the service order list.
    const PILL: Record<Kind, string> = {
        Item: "progress",
        Box: "scheduled",
        Labour: "completed",
    };

    //  One list row 
    // The list component makes one column per field below, in this order.
    // Items, boxes and labour share most fields, so these are the general
    // ones; a field that doesn't apply (labour has no quantity) is left null
    // and the list shows "—" to represent that there isn't anything on this field.
    type Row = {
        id: number; // unique across all three tables, see keyOf()
        type: Kind;
        sku: string | null;
        name: string;
        price: number | null;
        cost: number | null;
        quantity: number | null;
        details: string | null;
    };

    // Items, boxes and labour each number their rows from 1, so an item and
    // a box can both have id 3. The list needs a unique id per row, so the
    // real id is spread out by 3 and the type's position is added:
    //   Item #3 -> 9, Box #3 -> 10, Labour #3 -> 11.
    // realId() undoes that for display.
    const keyOf = (kind: Kind, id: number) => id * 3 + KINDS.indexOf(kind);
    const realId = (key: number) => Math.floor(key / 3);

    //  Loading 
    let rows: Row[] = $state([]);
    let loading = $state(true);
    let loadError: string | null = $state(null);

    onMount(async () => {
        if (!("__TAURI_INTERNALS__" in window)) {
            loadError = "Open this page inside the Tauri window (deno task tauri dev) to load data.";
            loading = false;
            return;
        }
        try {
            const [items, boxes, labours] = await Promise.all([
                invoke<Item[]>("read_item"),
                invoke<ItemBox[]>("read_item_box"),
                invoke<Labour[]>("read_labour"),
            ]);
            // A box says "10 × Brake pad": look up the item name by id.
            const itemName = new Map(items.map((i) => [i.id, i.name]));

            rows = [
                ...items.map((i): Row => ({
                    id: keyOf("Item", i.id),
                    type: "Item",
                    sku: i.sku,
                    name: i.name,
                    price: i.price,
                    cost: i.cost,
                    quantity: i.quantity,
                    details: null,
                })),
                ...boxes.map((b): Row => ({
                    id: keyOf("Box", b.id),
                    type: "Box",
                    sku: b.sku,
                    name: b.name,
                    price: b.price,
                    cost: b.cost,
                    quantity: b.quantity,
                    details:
                        b.containedItemId === null
                            ? null
                            : `${b.containedQuantity ?? "?"} × ${itemName.get(b.containedItemId) ?? "unknown item"}`,
                })),
                // The duration's unit is stated as minutes
                ...labours.map((l): Row => ({
                    id: keyOf("Labour", l.id),
                    type: "Labour",
                    sku: l.sku,
                    name: l.name,
                    price: l.price,
                    cost: l.cost,
                    quantity: null,
                    details: l.duration === null ? null : `${l.duration} min`,
                })),
            ];
        } catch (error) {
            loadError = `Couldn't load the list: ${error}`;
        } finally {
            loading = false;
        }
    });

    //  Showing and sorting 
    type Show = "all" | Kind;
    type SortBy = "type" | "name";

    let show: Show = $state("all");
    let sortBy: SortBy = $state("type");

    // The list component calls this for every row and keeps the ones that
    // return true. It is rebuilt whenever `show` changes.
    const filters = $derived({
        filteredCondition(value: Row): value is Row {
            return show === "all" || value.type === show;
        },
    });

    // Sorted by type (Items, then Boxes, then Labour), or by name. Either
    // way, ties are broken by name and then id so the order is stable.
    const sorted = $derived(
        [...rows].sort((a, b) => {
            const byType = KINDS.indexOf(a.type) - KINDS.indexOf(b.type);
            const byName = a.name.localeCompare(b.name);
            return (sortBy === "type" ? byType || byName : byName || byType) || a.id - b.id;
        }),
    );

    const money = (value: number | null) => (value === null ? null : `$${value.toFixed(2)}`);
</script>

<section class="inv-screen">
    <div class="table-toolbar inv-toolbar">
        <label class="inv-control">
            <span class="input-label">Show</span>
            <select class="form-input" bind:value={show}>
                <option value="all">All types</option>
                <option value="Item">Items</option>
                <option value="Box">Boxes</option>
                <option value="Labour">Labour</option>
            </select>
        </label>
        <label class="inv-control">
            <span class="input-label">Sort by</span>
            <select class="form-input" bind:value={sortBy}>
                <option value="type">Type</option>
                <option value="name">Name</option>
            </select>
        </label>
        <a class="btn btn-primary inv-new" href="/inventory/itemCreation">Create new</a>
    </div>

    {#if loadError}
        <div class="inv-messages">
            <span class="cell-sub-text">{loadError}</span>
        </div>
    {/if}

    {#if !loading}
        <List
            items={sorted}
            filter={filters}
            cells={{ id: idCell, type: typeCell, price: priceCell, cost: costCell }}
            widths={{ id: "64px", type: "110px", sku: "130px", price: "100px", cost: "100px", quantity: "90px" }}
        ></List>
    {/if}

    <!-- The number shown is the real id, not the unique one the list needs -->
    {#snippet idCell(row: Row)}
        {realId(row.id)}
    {/snippet}

    <!-- Colored pill, same look as the status pills on service orders -->
    {#snippet typeCell(row: Row)}
        <span class="status-pill status-pill-{PILL[row.type]}">{row.type}</span>
    {/snippet}

    {#snippet priceCell(row: Row)}
        {#if row.price === null}<span class="cell-sub-text">—</span>{:else}{money(row.price)}{/if}
    {/snippet}

    {#snippet costCell(row: Row)}
        {#if row.cost === null}<span class="cell-sub-text">—</span>{:else}{money(row.cost)}{/if}
    {/snippet}
</section>

<style>
    /* Same screen layout as the service order list */
    .inv-screen {
        width: 100%;
        min-height: 100vh;
        box-sizing: border-box;
        background: var(--surface-subtle, #f1f5f9);
        font-family: var(--font-sans, "DM Sans", sans-serif);
    }
    .inv-toolbar {
        justify-content: flex-start;
        align-items: flex-end;
        gap: 16px;
    }
    .inv-control {
        display: flex;
        flex-direction: column;
        gap: 4px;
    }
    .inv-new {
        margin-left: auto;
    }
    .inv-messages {
        width: calc(100% - 32px);
        max-width: 1100px;
        margin: 16px auto 0;
        box-sizing: border-box;
    }
</style>