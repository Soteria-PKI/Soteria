<script lang="ts">
    import List from "../../helper/list.svelte";
    import type { CompleteServiceOrder } from "$lib/types/CompleteServiceOrder";
    import type { ServiceOrderSaveResult } from "$lib/types/ServiceOrderSaveResult";
    import type { SoStatus } from "$lib/types/SoStatus";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import {
        STATUS_FINISHED,
        loadSoStatuses,
        nextStatus,
        previousStatus,
        statusName,
        statusRank,
        statusVariantOf,
    } from "$lib/serviceOrderStatus";
    import { soNotice } from "$lib/state/serviceOrderNotice.svelte";

    // One list row: the order's own fields, its status, and the names of
    // everything on it, placed before the notes so the column order reads
    // naturally.
    type Row = {
        id: number;
        status: number;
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
        status: so.statusId,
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
    let statuses: SoStatus[] = $state([]);
    let Myfilters = {
        filteredCondition(value: Row, index: number, array: Row[]): value is Row {
            return true;
        }
    }

    // Grouped by status from top to bottom (Fini, En cours, En attente), then
    // by SO number. Re-sorts when an arrow moves an order to another status.
    const sorted = $derived(
        [...items].sort((a, b) => statusRank(b.status) - statusRank(a.status) || a.id - b.id),
    );

    let actionError: string | null = $state(null);

    onMount(async () => {
        try {
            const [orders, s] = await Promise.all([
                invoke<CompleteServiceOrder[]>("read_complete_service_order"),
                loadSoStatuses(),
            ]);
            items = orders.map(toRow);
            statuses = s;
        } catch (error) {
            actionError = `Couldn't load service orders: ${error}`;
        }
    });

    // Steps an order to the next or previous status. Stock is taken or put
    // back by the backend; going below zero is allowed but warned about.
    let moving: number | null = $state(null);

    async function moveStatus(row: Row, statusId: number | undefined) {
        if (statusId === undefined || moving !== null) return;
        const name = statusName(statuses, statusId) ?? "the next status";
        if (
            statusId === STATUS_FINISHED &&
            !confirm(`Mark service order #${row.id} as ${name}? It can't be changed afterwards.`)
        )
            return;
        moving = row.id;
        actionError = null;
        try {
            const result = await invoke<ServiceOrderSaveResult>("set_service_order_status", {
                id: row.id,
                statusId,
            });
            row.status = statusId;
            soNotice.warnings = result.warnings;
        } catch (error) {
            actionError = `Couldn't change service order #${row.id}: ${error}`;
        } finally {
            moving = null;
        }
    }

    async function deleteOrder(order: Row) {
        if (!confirm(`Delete service order #${order.id}? This can't be undone.`)) return;
        actionError = null;
        try {
            // Also removes the order's items, labour and assemblies, and gives
            // back its stock unless it is finished.
            await invoke("delete_complete_service_order", { id: order.id });
            items = items.filter((o) => o.id !== order.id);
        } catch (error) {
            actionError = `Couldn't delete service order #${order.id}: ${error}`;
        }
    }

    const rowClass = (row: Row) => {
        const variant = statusVariantOf(row.status);
        return variant ? `row-status-${variant}` : undefined;
    };
</script>

<section class="so-screen">
    <div class="table-toolbar so-toolbar">
        <a class="btn btn-primary" href="/ServiceOrder/Edit">New service order</a>
    </div>

    {#if actionError || soNotice.warnings.length > 0}
        <div class="so-messages">
            {#if actionError}
                <span class="cell-sub-text">{actionError}</span>
            {/if}
            {#if soNotice.warnings.length > 0}
                <span class="status-pill status-pill-critical" title={soNotice.warnings.join("\n")}>
                    Stock below zero: {soNotice.warnings.join(", ")}
                </span>
                <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    onclick={() => (soNotice.warnings = [])}
                >
                    Dismiss
                </button>
            {/if}
        </div>
    {/if}

    <List
        items={sorted}
        filter={Myfilters}
        href={(order) => `/ServiceOrder/Edit?id=${order.id}`}
        onDelete={deleteOrder}
        cells={{ status: statusCell, contents: contentsCell }}
        widths={{ id: "64px", status: "160px" }}
        {rowClass}
    ></List>

    <!-- Status pill (same as the purchase order list) with arrows to step it -->
    {#snippet statusCell(row: Row)}
        {@const variant = statusVariantOf(row.status)}
        {@const next = nextStatus(row.status)}
        {@const previous = previousStatus(row.status)}
        <span class="so-status">
            <span class="status-pill {variant ? `status-pill-${variant}` : ''}">
                {statusName(statuses, row.status) ?? "—"}
            </span>
            {#if row.status !== STATUS_FINISHED}
                <button
                    type="button"
                    class="btn-row-action"
                    title={next ? `Move to ${statusName(statuses, next)}` : ""}
                    aria-label="Next status"
                    disabled={!next || moving !== null}
                    onclick={() => moveStatus(row, next)}
                >▲</button>
                <button
                    type="button"
                    class="btn-row-action"
                    title={previous ? `Move back to ${statusName(statuses, previous)}` : ""}
                    aria-label="Previous status"
                    disabled={!previous || moving !== null}
                    onclick={() => moveStatus(row, previous)}
                >▼</button>
            {/if}
        </span>
    {/snippet}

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
    .so-toolbar {
        justify-content: flex-end;
    }
    /* Messages sit under the toolbar, in line with the table */
    .so-messages {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 8px;
        width: calc(100% - 32px);
        max-width: 1100px;
        margin: 16px auto 0;
        box-sizing: border-box;
    }
    .so-status {
        display: inline-flex;
        align-items: center;
        gap: 2px;
    }
    .so-status :global(.btn-row-action) {
        padding: 2px 4px;
        font-size: 11px;
        line-height: 1;
    }
    .so-status :global(.btn-row-action:disabled) {
        opacity: 0.3;
        cursor: default;
    }
</style>
