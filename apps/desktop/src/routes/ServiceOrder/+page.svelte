<script lang="ts">
    import List from "../../helper/list.svelte";
    import type { CompleteServiceOrder } from "$lib/types/CompleteServiceOrder";
    import type { ServiceOrderSaveResult } from "$lib/types/ServiceOrderSaveResult";
    import type { SoStatus } from "$lib/types/SoStatus";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
    import {
        STATUS_ARCHIVED,
        STATUS_FINISHED,
        STATUS_WAITING,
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
        // Column for Archive / Restore, drawn by actionCell (SS-248)
        action: null;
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
        action: null,
    });

    let items: Row[] = $state([]);
    let statuses: SoStatus[] = $state([]);
    // Archived orders show only when "Show archived" is on (SS-248)
    let showArchived = $state(false);
    let Myfilters = {
        filteredCondition(value: Row, index: number, array: Row[]): value is Row {
            return showArchived || value.status !== STATUS_ARCHIVED;
        }
    }

    // Grouped by status from top to bottom (Fini, En cours, En attente), then
    // by SO number. Re-sorts when an arrow moves an order to another status.
    // Archived orders go last (SS-248).
    const sorted = $derived(
        [...items].sort(
            (a, b) =>
                Number(a.status === STATUS_ARCHIVED) - Number(b.status === STATUS_ARCHIVED) ||
                statusRank(b.status) - statusRank(a.status) ||
                a.id - b.id,
        ),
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

    // Orders are archived, never deleted (SS-248). Archive asks first; backend
    // gives back stock of an "En cours" order. Restore goes to "En attente".
    let archiving: Row | null = $state(null);
    // Archive button that opened dialog: gets focus back on Cancel
    let archiveButton: HTMLButtonElement | null = null;

    function cancelArchive() {
        archiving = null;
        archiveButton?.focus();
    }

    async function archiveOrder() {
        const row = archiving;
        archiving = null;
        if (row) await moveStatus(row, STATUS_ARCHIVED);
    }

    const rowClass = (row: Row) => {
        if (row.status === STATUS_ARCHIVED) return "so-row-archived";
        const variant = statusVariantOf(row.status);
        return variant ? `row-status-${variant}` : undefined;
    };
</script>

<section class="so-screen">
    <div class="table-toolbar so-toolbar">
        <a class="btn btn-primary" href="/ServiceOrder/Edit">New service order</a>
        <label class="switch-label">
            <input type="checkbox" class="switch" role="switch" bind:checked={showArchived} />
            Show archived
        </label>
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
        cells={{ status: statusCell, contents: contentsCell, action: actionCell }}
        widths={{ id: "64px", status: "160px", action: "84px" }}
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
            {#if row.status !== STATUS_FINISHED && row.status !== STATUS_ARCHIVED}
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

    <!-- Archive (not on "Fini" orders), or Restore on archived orders (SS-248) -->
    {#snippet actionCell(row: Row)}
        {#if row.status === STATUS_ARCHIVED}
            <button
                type="button"
                class="btn btn-secondary btn-sm"
                disabled={moving !== null}
                onclick={() => moveStatus(row, STATUS_WAITING)}
            >
                Restore
            </button>
        {:else}
            <button
                type="button"
                class="btn btn-secondary btn-sm"
                title={row.status === STATUS_FINISHED ? "A finished order can't be archived" : ""}
                disabled={row.status === STATUS_FINISHED || moving !== null}
                onclick={(e) => {
                    archiveButton = e.currentTarget;
                    archiving = row;
                }}
            >
                Archive
            </button>
        {/if}
    {/snippet}
</section>

{#if archiving}
    <ConfirmDialog
        title="Archive service order #{archiving.id}?"
        confirmLabel="Archive"
        busy={moving !== null}
        onconfirm={archiveOrder}
        oncancel={cancelArchive}
    />
{/if}

<style>
    /* Matches the purchase orders screen */
    .so-screen {
        width: 100%;
        min-height: 100vh;
        box-sizing: border-box;
        background: var(--surface-subtle, #f1f5f9);
        font-family: var(--font-sans, "DM Sans", sans-serif);
    }
    /* New service order at left, Show archived at right (SS-248) */
    .so-toolbar {
        justify-content: space-between;
    }
    /* Archived rows: gray text, no status tint (SS-248) */
    .so-screen :global(.so-row-archived td),
    .so-screen :global(.so-row-archived .order-link) {
        color: var(--text-muted, #64748b);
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
