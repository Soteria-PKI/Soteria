<script lang="ts">
    import List from "../../helper/list.svelte";
    import type { CompleteServiceOrder } from "$lib/types/CompleteServiceOrder";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";

    // One list row: the order's own fields plus the names of everything on it,
    // placed before the notes so the column order reads naturally.
    type Row = {
        id: number;
        dateCreated: string;
        dateDue: string | null;
        employeeId: number | null;
        customerId: number | null;
        contents: string[];
        notesReceipt: string | null;
        notesInternal: string | null;
    };

    // Items first, then labour, then assemblies (each sorted by name).
    const toRow = ({ serviceOrder: so, items, labours, assemblies }: CompleteServiceOrder): Row => ({
        id: so.id,
        dateCreated: so.dateCreated,
        dateDue: so.dateDue,
        employeeId: so.employeeId,
        customerId: so.customerId,
        contents: [
            ...items.map((l) => l.item.name),
            ...labours.map((l) => l.labour.name),
            ...assemblies.map((l) => l.assembly.name),
        ],
        notesReceipt: so.notesReceipt,
        notesInternal: so.notesInternal,
    });

    let items: Row[] = $state([]);
    let Myfilters = {
        filteredCondition(value: Row, index: number, array: Row[]): value is Row {
            return true;
        }
    }

    onMount(async () => {
        try {
            const orders = await invoke<CompleteServiceOrder[]>("read_complete_service_order");
            items = orders.map(toRow);
        } catch (error) {
            console.error("Failed to load service orders:", error);
        }
    });

    let deleteError: string | null = $state(null);

    async function deleteOrder(order: Row) {
        if (!confirm(`Delete service order #${order.id}? This can't be undone.`)) return;
        deleteError = null;
        try {
            // Also removes the order's items, labour and assemblies.
            await invoke("delete_complete_service_order", { id: order.id });
            items = items.filter((o) => o.id !== order.id);
        } catch (error) {
            deleteError = `Couldn't delete service order #${order.id}: ${error}`;
        }
    }
</script>

<section class="so-screen">
    <div class="table-toolbar">
        {#if deleteError}
            <span class="cell-sub-text">{deleteError}</span>
        {/if}
        <a class="btn btn-primary" href="/ServiceOrder/Edit">New service order</a>
    </div>

    <List
        items={items}
        filter={Myfilters}
        href={(order) => `/ServiceOrder/Edit?id=${order.id}`}
        onDelete={deleteOrder}
        cells={{ contents: contentsCell }}
    ></List>

    <!-- Same as the purchase order list's Contents column -->
    {#snippet contentsCell(row: Row)}
        <span title={row.contents.join("\n")}>
            {#if row.contents.length === 0}
                <span class="cell-sub-text">—</span>
            {:else}
                {row.contents[0]}
                {#if row.contents.length > 1}
                    <span class="cell-sub-text">+{row.contents.length - 1} more</span>
                {/if}
            {/if}
        </span>
    {/snippet}
</section>

<style>
    /* Matches the purchase orders screen */
    .so-screen {
        width: 100%;
        min-height: 100vh;
        box-sizing: border-box;
        background: var(--surface-subtle, #f1f5f9);
        font-family: var(--font-sans, "DM Sans", sans-serif);
    }
    .table-toolbar {
        justify-content: flex-end;
    }
</style>
