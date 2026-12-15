<script lang="ts">
    import List from "../../helper/list.svelte";
    import type { CompleteServiceOrder } from "$lib/types/CompleteServiceOrder";
    import type { ServiceOrderSaveResult } from "$lib/types/ServiceOrderSaveResult";
    import type { SoStatus } from "$lib/types/SoStatus";
    import { invoke } from "@tauri-apps/api/core";
    import { onMount } from "svelte";
    import Banner from "$lib/components/Banner.svelte";
    import Dialog from "$lib/components/Dialog.svelte";
    import Icon from "$lib/components/Icon.svelte";
    import { fuzzyFilter } from "$lib/fuzzy";
    import {
        STATUS_ARCHIVED,
        STATUS_FINISHED,
        STATUS_IN_PROGRESS,
        STATUS_WAITING,
        loadSoStatuses,
        nextStatus,
        previousStatus,
        statusName,
        statusRank,
        statusVariantOf,
    } from "$lib/serviceOrderStatus";
    import { goto } from "$app/navigation";
    import { belowZeroText, neededForOrdersKeys } from "$lib/reorderList";
    import type { ReorderRow } from "$lib/types/ReorderRow";

    // One list row: the order's own fields, its status, and the names of
    // everything on it, placed before the notes so the column order reads
    // naturally.
    type Row = {
        id: number;
        status: number;
        // "New" pill of a new web appointment, drawn by newCell (SS-279)
        isNew: boolean;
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
    const toRow = ({ serviceOrder: so, items, labours, assemblies, isNew }: CompleteServiceOrder): Row => ({
        id: so.id,
        status: so.statusId,
        isNew,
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
    let search = $state("");

    type Tab = "All" | number;
    let activeTab: Tab = $state("All");
    const tabs = $derived<{ value: Tab; label: string }[]>([
        { value: "All", label: "All" },
        ...[STATUS_WAITING, STATUS_IN_PROGRESS, STATUS_FINISHED].map((id) => ({
            value: id,
            label: statusName(statuses, id) ?? "",
        })),
    ]);
    const tabFilter = {
        filteredCondition(value: Row, index: number, array: Row[]): value is Row {
            return activeTab === "All" || value.status === activeTab;
        },
    };
    const shown = (row: Row) => showArchived || row.status !== STATUS_ARCHIVED;
    const archivedFilter = {
        filteredCondition(value: Row, index: number, array: Row[]): value is Row {
            return shown(value);
        },
    };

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

    const searchFields = (row: Row) => [
        row.id,
        statusName(statuses, row.status),
        row.dateCreated,
        row.dateDue,
        row.employeeId,
        row.customerId,
        ...row.contents,
        row.notesReceipt,
        row.notesInternal,
    ];

    // Tab counts follow these rows: search matches that the switch shows.
    // List gets all rows and does same search, so its headers stay.
    const searched = $derived(fuzzyFilter(sorted.filter(shown), search, searchFields));
    const countFor = (tab: Tab) =>
        tab === "All" ? searched.length : searched.filter((row) => row.status === tab).length;

    let actionError: string | null = $state(null);
    // Shown alone in list rows (G14)
    let loadError: string | null = $state(null);

    // "Needed for SO's" rows of reorder list (SS-260), so banner and list
    // agree. Banner shows while count is 1 or more; a status move changes
    // stock, so it reads again.
    let belowZero = $state(0);
    // Reads can overlap; only latest one sets count.
    let countToken = 0;

    async function countBelowZero() {
        const token = ++countToken;
        try {
            const rows = await invoke<ReorderRow[]>("read_reorder_list");
            if (token === countToken) belowZero = neededForOrdersKeys(rows).size;
        } catch (error) {
            console.error(error);
        }
    }

    onMount(async () => {
        countBelowZero();
        try {
            const [orders, s] = await Promise.all([
                invoke<CompleteServiceOrder[]>("read_complete_service_order"),
                loadSoStatuses(),
            ]);
            items = orders.map(toRow);
            statuses = s;
        } catch (error) {
            loadError = `Couldn't load service orders: ${error}`;
        }
    });

    // Steps an order to the next or previous status. Stock is taken or put
    // back by the backend; going below zero is allowed but warned about.
    let moving: number | null = $state(null);
    // Order that waits for "Mark as Fini?" to be confirmed
    let finishing: Row | null = $state(null);

    function stepStatus(row: Row, statusId: number | undefined) {
        if (statusId === STATUS_FINISHED) finishing = row;
        else moveStatus(row, statusId);
    }

    async function moveStatus(row: Row, statusId: number | undefined) {
        if (statusId === undefined || moving !== null) return;
        moving = row.id;
        actionError = null;
        try {
            await invoke<ServiceOrderSaveResult>("set_service_order_status", {
                id: row.id,
                statusId,
            });
            row.status = statusId;
            await countBelowZero();
        } catch (error) {
            actionError = `Couldn't change service order #${row.id}: ${error}`;
        } finally {
            moving = null;
        }
    }

    async function finishOrder() {
        const row = finishing;
        finishing = null;
        if (row) await moveStatus(row, STATUS_FINISHED);
    }

    // Orders are archived, never deleted (SS-248). Archive asks first; backend
    // gives back stock of an "En cours" order. Restore goes to "En attente".
    let archiving: Row | null = $state(null);

    async function archiveOrder() {
        const row = archiving;
        archiving = null;
        if (row) await moveStatus(row, STATUS_ARCHIVED);
    }

    const rowClass = (row: Row) => {
        if (row.status === STATUS_ARCHIVED) return "row-muted";
        const variant = statusVariantOf(row.status);
        return variant ? `row-status-${variant}` : undefined;
    };
</script>

<section class="so-screen page-scroll">
    <div class="page-toolbar">
        <div class="search-input-wrapper">
            <span class="table-search-icon"><Icon name="search" size="sm" /></span>
            <input
                class="table-search-input"
                type="search"
                placeholder="Search service orders…"
                aria-label="Search service orders"
                bind:value={search}
            />
        </div>

        <div class="status-filter-bar">
            {#each tabs as tab (tab.value)}
                <button
                    type="button"
                    class={["filter-btn", { active: activeTab === tab.value }]}
                    aria-pressed={activeTab === tab.value}
                    onclick={() => (activeTab = tab.value)}
                >
                    {tab.label}
                    <span class={["count-chip", { "count-chip-accent": activeTab === tab.value }]}>
                        {countFor(tab.value)}
                    </span>
                </button>
            {/each}
        </div>

        <label class="switch-label">
            <input type="checkbox" class="switch" role="switch" bind:checked={showArchived} />
            Show archived
        </label>

        <a class="btn btn-primary" href="/ServiceOrder/Edit">New service order</a>
    </div>

    {#if actionError || belowZero > 0}
        <div class="so-messages">
            {#if belowZero > 0}
                <Banner
                    tone="error"
                    actionLabel="See reorder list"
                    onaction={() => goto("/purchase-orders/reorder")}
                >
                    {belowZeroText(belowZero)}
                </Banner>
            {/if}
            {#if actionError}
                <Banner tone="error">{actionError}</Banner>
            {/if}
        </div>
    {/if}

    <List
        items={sorted}
        filter={[archivedFilter, tabFilter]}
        {search}
        {searchFields}
        href={(order) => `/ServiceOrder/Edit?id=${order.id}`}
        cells={{ status: statusCell, isNew: newCell, contents: contentsCell, action: actionCell }}
        widths={{
            id: "var(--table-col-narrow-width)",
            status: "var(--table-col-md-width)",
            isNew: "var(--table-col-narrow-width)",
            action: "var(--table-col-narrow-width)",
        }}
        headers={{ isNew: "" }}
        headerLabels={{ isNew: "New" }}
        {rowClass}
        error={loadError}
    ></List>

    <!-- Status pill (same as the purchase order list) with steps to move it -->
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
                    class="icon-btn icon-btn-ghost icon-btn-xs"
                    title={next ? `Move to ${statusName(statuses, next)}` : ""}
                    aria-label="Next status"
                    disabled={!next || moving !== null}
                    onclick={() => stepStatus(row, next)}
                >
                    <Icon name="chevron-up" size="xs" />
                </button>
                <button
                    type="button"
                    class="icon-btn icon-btn-ghost icon-btn-xs"
                    title={previous ? `Move back to ${statusName(statuses, previous)}` : ""}
                    aria-label="Previous status"
                    disabled={!previous || moving !== null}
                    onclick={() => stepStatus(row, previous)}
                >
                    <Icon name="chevron-down" size="xs" />
                </button>
            {/if}
        </span>
    {/snippet}

    <!-- Pill only on an order of a new web appointment; empty cell keeps dates aligned -->
    {#snippet newCell(row: Row)}
        {#if row.isNew}
            <span class="status-pill status-pill-awaiting">New</span>
        {/if}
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
                onclick={() => (archiving = row)}
            >
                Archive
            </button>
        {/if}
    {/snippet}
</section>

{#if archiving}
    <Dialog
        title="Archive service order #{archiving.id}?"
        tone="danger"
        confirmLabel="Archive"
        busy={moving !== null}
        onconfirm={archiveOrder}
        oncancel={() => (archiving = null)}
    />
{/if}

{#if finishing}
    <Dialog
        title="Mark service order #{finishing.id} as Fini?"
        tone="danger"
        confirmLabel="Mark as Fini"
        busy={moving !== null}
        onconfirm={finishOrder}
        oncancel={() => (finishing = null)}
    >
        <p>It can't be changed afterwards.</p>
    </Dialog>
{/if}

<style>
    /* Own scroll container, so the toolbar stays pinned to the top */
    .so-screen {
        background: var(--bg-page);
    }
    /* Banners sit under the toolbar, above the table */
    .so-messages {
        display: flex;
        flex-direction: column;
        gap: var(--space-8);
        padding: var(--layout-page-padding) var(--layout-page-gutter) 0;
    }
    .so-status {
        display: inline-flex;
        align-items: center;
        gap: var(--space-2);
    }
</style>
