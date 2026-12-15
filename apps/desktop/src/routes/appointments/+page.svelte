<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { invoke } from "@tauri-apps/api/core";
  import AppointmentDetails from "$lib/components/AppointmentDetails.svelte";
  import AppointmentPopover from "$lib/components/AppointmentPopover.svelte";
  import Banner from "$lib/components/Banner.svelte";
  import Dialog from "$lib/components/Dialog.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import WebConnectionDialog from "$lib/components/WebConnectionDialog.svelte";
  import {
    addDays,
    appointmentNumber,
    byDateTime,
    dayLabel,
    lastSyncLabel,
    monthLabel,
    orderHref,
    parseIso,
    toIso,
    viewFromQuery,
    webErrorText,
    weekLabel,
    type AppointmentsView,
  } from "$lib/appointments";
  import { fuzzyFilter } from "$lib/fuzzy";
  import { rowClick, rowKey } from "$lib/rowLink";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";
  import type { WebSyncStatus } from "$lib/types/WebSyncStatus";
  import MonthView from "./MonthView.svelte";
  import WeekView from "./WeekView.svelte";

  type Filter = "upcoming" | "past" | "all";
  type SortKey = "date" | "time";

  const VIEW_KEY = "appointments.view";
  const today = toIso(new Date());

  let rows = $state<AppointmentRow[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let deleteError = $state<string | null>(null);
  let search = $state("");
  let activeFilter = $state<Filter>("upcoming");
  let sort = $state<{ key: SortKey; ascending: boolean }>({
    key: "date",
    ascending: true,
  });
  let view = $state<AppointmentsView>("list");
  /** A date in shown month or week. */
  let anchor = $state(today);
  let selected = $state<{ row: AppointmentRow; box: DOMRect } | null>(null);

  // Last view is a convenience only: storage can be missing or blocked.
  function setView(next: AppointmentsView) {
    view = next;
    selected = null;
    try {
      localStorage.setItem(VIEW_KEY, next);
    } catch {
      // Keep view for this visit only.
    }
  }

  onMount(async () => {
    try {
      const saved = localStorage.getItem(VIEW_KEY);
      if (saved === "month" || saved === "week") view = saved;
    } catch {
      // Start in list view.
    }
    // Back link of a service order opened here gives view and period.
    const back = viewFromQuery(page.url.searchParams);
    if (back.view) view = back.view;
    if (back.date) anchor = back.date;
    await readAppointments();
    await sync();
  });

  async function readAppointments() {
    try {
      rows = await invoke<AppointmentRow[]>("read_appointments");
      loadError = null;
    } catch (e) {
      loadError = String(e);
    } finally {
      loading = false;
    }
  }

  // Web sync (SS-275, Q48): on page open, Refresh, Try again and after Save
  // of Web connection. sync_web fails only on local database problems; a web
  // failure comes back in lastError.
  let syncStatus = $state<WebSyncStatus | null>(null);
  let syncing = $state(false);
  // Asked while a sync runs (Save of new settings): run once more after it.
  let syncAgain = false;
  let syncError = $state<string | null>(null);
  let connectionOpen = $state(false);

  const webBanner = $derived(
    syncStatus === null
      ? null
      : !syncStatus.setUp
        ? "not-set-up"
        : syncStatus.lastError
          ? "error"
          : null,
  );

  // sync_web gives status also when not set up (then it sends nothing).
  async function sync() {
    syncAgain = true;
    if (syncing) return;
    syncing = true;
    while (syncAgain) {
      syncAgain = false;
      syncError = null;
      try {
        syncStatus = await invoke<WebSyncStatus>("sync_web");
        if (syncStatus.setUp) await readAppointments();
      } catch (e) {
        syncError = String(e);
      }
    }
    syncing = false;
  }

  const filters: { label: string; value: Filter }[] = [
    { label: "Upcoming", value: "upcoming" },
    { label: "Past", value: "past" },
    { label: "All", value: "all" },
  ];

  const inFilter = (r: AppointmentRow, filter: Filter) =>
    filter === "all" ||
    (filter === "upcoming") === r.appointment.dateOccurring >= today;

  const matches = $derived(
    fuzzyFilter(rows, search, (r) => [
      appointmentNumber(r),
      r.customerName,
      r.serviceName,
    ]),
  );

  // While a search is on, each tab counts its matches.
  const countFor = (filter: Filter) =>
    matches.filter((r) => inFilter(r, filter)).length;

  // Date sorts by date, then time inside a day; Time sorts by time of day,
  // then date.
  const byTimeDate = (a: AppointmentRow, b: AppointmentRow) =>
    a.appointment.timeOccurring.localeCompare(b.appointment.timeOccurring) ||
    a.appointment.dateOccurring.localeCompare(b.appointment.dateOccurring);

  const visible = $derived.by(() => {
    const compare = sort.key === "date" ? byDateTime : byTimeDate;
    return matches
      .filter((r) => inFilter(r, activeFilter))
      .sort((a, b) => (sort.ascending ? compare(a, b) : compare(b, a)));
  });

  // Without rows, list shows its load error alone in rows instead (G14).
  const loadErrorOnTop = $derived(
    loadError !== null && (view !== "list" || visible.length > 0),
  );

  function sortBy(key: SortKey) {
    sort =
      sort.key === key
        ? { key, ascending: !sort.ascending }
        : { key, ascending: true };
  }

  const ariaSort = (key: SortKey) =>
    sort.key !== key ? "none" : sort.ascending ? "ascending" : "descending";

  // Calendar shows all approved appointments, whatever list filter is on.
  const byDate = $derived.by(() => {
    const map = new Map<string, AppointmentRow[]>();
    for (const r of [...rows].sort(byDateTime)) {
      const date = r.appointment.dateOccurring;
      map.set(date, [...(map.get(date) ?? []), r]);
    }
    return map;
  });

  // Previous and next move one month or one week.
  function step(direction: number) {
    selected = null;
    if (view === "week") {
      anchor = addDays(anchor, 7 * direction);
    } else {
      const first = parseIso(`${anchor.slice(0, 7)}-01`);
      first.setMonth(first.getMonth() + direction);
      anchor = toIso(first);
    }
  }

  function showWeekOf(date: string) {
    anchor = date;
    setView("week");
  }

  // Opening a popover clears "New" (SS-279). Row is a $state proxy, so list
  // and calendar update without a reload.
  async function select(row: AppointmentRow, box: DOMRect) {
    selected = { row, box };

    if (!row.appointment.isNew) return;

    try {
      await invoke("mark_appointment_seen", { id: row.appointment.id });
      row.appointment.isNew = false;
    } catch (e) {
      // "New" stays shown until next open; nothing else depends on it.
      console.error(e);
    }
  }

  // Delete removes appointment only; its service order stays (SS-248).
  let deleting = $state<AppointmentRow | null>(null);
  let deleteBusy = $state(false);

  async function deleteAppointment() {
    if (!deleting) return;
    const id = deleting.appointment.id;
    deleteBusy = true;
    deleteError = null;
    try {
      await invoke("delete_appointment", { id });
      rows = rows.filter((r) => r.appointment.id !== id);
    } catch (e) {
      deleteError = `Couldn't delete appointment: ${e}`;
    } finally {
      deleting = null;
      deleteBusy = false;
    }
  }
</script>

{#snippet sortHeader(key: SortKey, label: string)}
  <th class="col-{key}" aria-sort={ariaSort(key)}>
    <span class="sort-head">
      {label}
      <button
        type="button"
        class="icon-btn icon-btn-ghost icon-btn-xs"
        aria-label="Sort by {label.toLowerCase()}"
        onclick={() => sortBy(key)}
      >
        <Icon
          name={sort.key !== key
            ? "sort"
            : sort.ascending
              ? "sort-asc"
              : "sort-desc"}
          size="xs"
        />
      </button>
    </span>
  </th>
{/snippet}

{#snippet errorBanner(message: string)}
  <Banner tone="error"><p>{message}</p></Banner>
{/snippet}

<section class="appointments-screen page-scroll">
  <h1 class="visually-hidden">Appointments</h1>

  <div class="page-toolbar">
    {#if view !== "list"}
      <h2 class="period-label">
        {view === "week" ? weekLabel(anchor) : monthLabel(anchor)}
      </h2>

      <div class="period-nav">
        <button
          type="button"
          class="btn btn-secondary btn-sm btn-icon-only"
          aria-label={view === "week" ? "Previous week" : "Previous month"}
          onclick={() => step(-1)}><Icon name="chevron-left" /></button
        >
        <button
          type="button"
          class="btn btn-secondary btn-sm"
          onclick={() => {
            selected = null;
            anchor = today;
          }}>Today</button
        >
        <button
          type="button"
          class="btn btn-secondary btn-sm btn-icon-only"
          aria-label={view === "week" ? "Next week" : "Next month"}
          onclick={() => step(1)}><Icon name="chevron-right" /></button
        >
      </div>
    {/if}

    <div class="status-filter-bar" role="group" aria-label="View">
      <button
        type="button"
        class={["filter-btn", { active: view === "list" }]}
        onclick={() => setView("list")}>List</button
      >
      <button
        type="button"
        class={["filter-btn", { active: view !== "list" }]}
        onclick={() => view === "list" && setView("month")}>Calendar</button
      >
    </div>

    {#if view !== "list"}
      <div class="status-filter-bar" role="group" aria-label="Calendar view">
        <button
          type="button"
          class={["filter-btn", { active: view === "month" }]}
          onclick={() => setView("month")}>Month</button
        >
        <button
          type="button"
          class={["filter-btn", { active: view === "week" }]}
          onclick={() => setView("week")}>Week</button
        >
      </div>
    {:else}
      <div class="search-input-wrapper">
        <span class="table-search-icon"><Icon name="search" size="sm" /></span>
        <input
          class="table-search-input"
          type="search"
          placeholder="Search appointments, customers…"
          bind:value={search}
        />
      </div>

      <div class="status-filter-bar">
        {#each filters as f (f.value)}
          <button
            type="button"
            class={["filter-btn", { active: activeFilter === f.value }]}
            onclick={() => (activeFilter = f.value)}
          >
            {f.label}
            <span
              class={[
                "count-chip",
                { "count-chip-accent": activeFilter === f.value },
              ]}>{countFor(f.value)}</span
            >
          </button>
        {/each}
      </div>
    {/if}

    <div class="web-sync">
      <span class="sync-status"
        >{lastSyncLabel(syncStatus?.lastSync ?? null, today)}</span
      >
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        disabled={syncing || syncStatus?.setUp === false}
        onclick={sync}>{syncing ? "Syncing…" : "Refresh"}</button
      >
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        onclick={() => (connectionOpen = true)}>Web connection…</button
      >
    </div>
  </div>

  {#if (loadErrorOnTop && loadError) || deleteError || syncError || webBanner}
    <div
      class={[
        "appointments-messages",
        { "appointments-messages-calendar": view !== "list" },
      ]}
    >
      {#if loadErrorOnTop && loadError}{@render errorBanner(loadError)}{/if}
      {#if deleteError}{@render errorBanner(deleteError)}{/if}
      {#if syncError}{@render errorBanner(syncError)}{/if}
      {#if webBanner === "not-set-up"}
        <!-- Shared Banner action can not be disabled: hidden while syncing -->
        <Banner
          tone="info"
          actionLabel={syncing ? undefined : "Set up…"}
          onaction={() => (connectionOpen = true)}
          ><p>The web portal is not set up.</p></Banner
        >
      {:else if webBanner === "error" && syncStatus?.lastError}
        <Banner
          tone="error"
          actionLabel={syncing ? undefined : "Try again"}
          onaction={sync}
          ><p>{webErrorText(syncStatus.lastError)}</p></Banner
        >
      {/if}
    </div>
  {/if}

  {#if view === "list"}
    <div class="appointments-results data-table-container">
      <div class="table-scroll-wrap">
        <table class="data-table">
          <thead>
            <tr>
              <th class="col-number">#</th>
              {@render sortHeader("date", "Date")}
              {@render sortHeader("time", "Time")}
              <th class="col-customer">Customer</th>
              <th class="col-service">Service</th>
              <!-- No header text (approved design): "New" pill speaks for itself -->
              <th class="col-new" aria-label="New"></th>
              <th class="col-booked">Booked on</th>
              <th class="col-order">Service order</th>
              <th class="col-action" aria-label="Actions"></th>
            </tr>
          </thead>

          <tbody>
            {#each visible as r (r.appointment.id)}
              <!-- Appointment has no page of its own: row opens its order -->
              {@const href =
                r.appointment.serviceOrderId === null
                  ? null
                  : orderHref(r.appointment.serviceOrderId, "list", anchor)}
              <tr
                class={{ "row-clickable": href }}
                tabindex={href ? 0 : undefined}
                onclick={(e) => href && rowClick(e, href)}
                onkeydown={(e) => href && rowKey(e, href)}
              >
                <td>{appointmentNumber(r)}</td>
                <td>
                  <span class="cell-primary-text">
                    {dayLabel(r.appointment.dateOccurring)}
                  </span>
                </td>
                <td>{r.appointment.timeOccurring}</td>
                <td>{r.customerName ?? "—"}</td>
                <td>{r.serviceName ?? "—"}</td>
                <td>
                  {#if r.appointment.isNew}
                    <span class="status-pill status-pill-awaiting">New</span>
                  {/if}
                </td>
                <td>{r.appointment.dateTaken}</td>
                <td>
                  {#if href}
                    <a class="order-link" {href}
                      >SO #{r.appointment.serviceOrderId}</a
                    >
                  {:else}
                    —
                  {/if}
                </td>
                <td class="col-action">
                  <button
                    type="button"
                    class="btn btn-danger-outline btn-sm"
                    onclick={() => (deleting = r)}>Delete</button
                  >
                </td>
              </tr>
            {:else}
              <tr>
                <td colspan="9" class="list-message">
                  {#if loadError && !loading}
                    {@render errorBanner(loadError)}
                  {:else}
                    <p class="empty-state">
                      {loading ? "Loading…" : "No appointments."}
                    </p>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {:else}
    <div class="appointments-calendar">
      {#if view === "month"}
        <MonthView
          {byDate}
          {anchor}
          {today}
          selectedId={selected?.row.appointment.id ?? null}
          onselect={select}
          onmore={showWeekOf}
        />
      {:else}
        <WeekView
          {byDate}
          {anchor}
          selectedId={selected?.row.appointment.id ?? null}
          onselect={select}
        />
      {/if}
    </div>
  {/if}
</section>

{#if selected}
  <AppointmentPopover
    row={selected.row}
    anchor={selected.box}
    {view}
    date={anchor}
    onclose={() => (selected = null)}
  />
{/if}

{#if deleting}
  <Dialog
    title="Delete appointment {appointmentNumber(deleting)}?"
    tone="danger"
    confirmLabel="Delete"
    busy={deleteBusy}
    onconfirm={deleteAppointment}
    oncancel={() => (deleting = null)}
  >
    <AppointmentDetails row={deleting} />
    <p class="delete-warning">This can't be undone.</p>
  </Dialog>
{/if}

<!-- Mounted per open, so it reads saved settings each time -->
{#if connectionOpen}
  <WebConnectionDialog
    onsaved={() => {
      connectionOpen = false;
      sync();
    }}
    oncancel={() => (connectionOpen = false)}
  />
{/if}

<style>
  /* List page preset: toolbar on top, table or calendar at full width. */
  .appointments-screen {
    display: flex;
    flex-direction: column;
    background: var(--bg-page);
  }

  .period-label {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--font-weight-bold);
    line-height: var(--line-height-normal);
    color: var(--text-title);
  }
  .period-nav {
    display: flex;
    gap: var(--space-6);
  }

  /* Banners sit under toolbar, above table or calendar */
  .appointments-messages {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: var(--layout-page-padding) var(--layout-page-gutter) 0;
  }
  .appointments-messages-calendar {
    padding-bottom: var(--layout-page-padding);
  }

  /* Same as other lists: full width under toolbar, page padding and gutter.
     No shrink, as screen is a flex column (for calendar height). */
  .appointments-results {
    flex: none;
    margin: var(--layout-page-padding) var(--layout-page-gutter);
    box-sizing: border-box;
  }

  /* Banner and empty text wrap; padding keeps Banner off row edges */
  .appointments-results .list-message {
    padding: var(--space-12);
    white-space: normal;
  }

  .col-number,
  .col-time,
  .col-new,
  .col-action {
    width: var(--table-col-narrow-width);
  }
  .col-date,
  .col-customer {
    width: var(--table-col-md-width);
  }
  .col-booked,
  .col-order {
    width: var(--table-col-sku-width);
  }
  .col-action {
    text-align: right;
  }

  .sort-head {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }

  .appointments-calendar {
    flex: 1;
    display: flex;
    flex-direction: column;
    background: var(--surface-main);
  }

  /* Sync status and actions at right end of toolbar, in list and calendar */
  .web-sync {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    margin-left: auto;
  }
  .sync-status {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .delete-warning {
    padding-top: var(--space-12);
    font-weight: var(--font-weight-bold);
  }
</style>
