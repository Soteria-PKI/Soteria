<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import AppointmentDetails from "$lib/components/AppointmentDetails.svelte";
  import AppointmentPopover from "$lib/components/AppointmentPopover.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import {
    addDays,
    appointmentNumber,
    byDateTime,
    dayLabel,
    monthLabel,
    parseIso,
    toIso,
    weekLabel,
  } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";
  import MonthView from "./MonthView.svelte";
  import WeekView from "./WeekView.svelte";

  type View = "list" | "month" | "week";
  type Filter = "upcoming" | "past" | "all";
  type SortKey = "date" | "time";

  const VIEW_KEY = "appointments.view";
  const today = toIso(new Date());

  let rows = $state<AppointmentRow[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let search = $state("");
  let activeFilter = $state<Filter>("upcoming");
  let sort = $state<{ key: SortKey; ascending: boolean }>({
    key: "date",
    ascending: true,
  });
  let view = $state<View>("list");
  /** A date in shown month or week. */
  let anchor = $state(today);
  let selected = $state<{ row: AppointmentRow; box: DOMRect } | null>(null);

  // Last view is a convenience only: storage can be missing or blocked.
  function setView(next: View) {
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
    try {
      rows = await invoke<AppointmentRow[]>("read_appointments");
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  });

  const filters: { label: string; value: Filter }[] = [
    { label: "Upcoming", value: "upcoming" },
    { label: "Past", value: "past" },
    { label: "All", value: "all" },
  ];

  const inFilter = (r: AppointmentRow, filter: Filter) =>
    filter === "all" ||
    (filter === "upcoming") === r.appointment.dateOccurring >= today;

  const countFor = (filter: Filter) =>
    rows.filter((r) => inFilter(r, filter)).length;

  // Date sorts by date, then time inside a day; Time sorts by time of day,
  // then date.
  const byTimeDate = (a: AppointmentRow, b: AppointmentRow) =>
    a.appointment.timeOccurring.localeCompare(b.appointment.timeOccurring) ||
    a.appointment.dateOccurring.localeCompare(b.appointment.dateOccurring);

  const visible = $derived.by(() => {
    const q = search.trim().toLowerCase();
    const compare = sort.key === "date" ? byDateTime : byTimeDate;
    return rows
      .filter(
        (r) =>
          inFilter(r, activeFilter) &&
          (!q ||
            String(appointmentNumber(r)).includes(q) ||
            (r.customerName ?? "").toLowerCase().includes(q) ||
            (r.serviceName ?? "").toLowerCase().includes(q)),
      )
      .sort((a, b) => (sort.ascending ? compare(a, b) : compare(b, a)));
  });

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

  // ‹ and › move one month or one week.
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

  // Delete removes appointment only; its service order stays (SS-248).
  let deleting = $state<AppointmentRow | null>(null);
  let deleteBusy = $state(false);

  async function deleteAppointment() {
    if (!deleting) return;
    const id = deleting.appointment.id;
    deleteBusy = true;
    error = null;
    try {
      await invoke("delete_appointment", { id });
      rows = rows.filter((r) => r.appointment.id !== id);
    } catch (e) {
      error = `Couldn't delete appointment: ${e}`;
    } finally {
      deleting = null;
      deleteBusy = false;
    }
  }
</script>

{#snippet sortHeader(key: SortKey, label: string)}
  <th class="col-{key}" aria-sort={ariaSort(key)}>
    <button
      type="button"
      class={["sort-btn", { active: sort.key === key }]}
      onclick={() => sortBy(key)}
    >
      {label}
      <span class="sort-arrow" aria-hidden="true">
        {sort.key !== key ? "↕" : sort.ascending ? "▲" : "▼"}
      </span>
    </button>
  </th>
{/snippet}

<section class="appointments-screen">
  <header class="appointments-header">
    <h1>Appointments</h1>
  </header>

  <div
    class={[
      "appointments-card data-table-container",
      { calendar: view !== "list" },
    ]}
  >
    <div class="table-toolbar appointments-toolbar">
      {#if view !== "list"}
        <h2 class="period-label">
          {view === "week" ? weekLabel(anchor) : monthLabel(anchor)}
        </h2>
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

        <div class="period-nav">
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            aria-label={view === "week" ? "Previous week" : "Previous month"}
            onclick={() => step(-1)}>‹</button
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
            class="btn btn-secondary btn-sm"
            aria-label={view === "week" ? "Next week" : "Next month"}
            onclick={() => step(1)}>›</button
          >
        </div>
      {/if}

      {#if view === "list"}
        <div class="search-input-wrapper">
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
              <span class="filter-count">{countFor(f.value)}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    {#if error}
      <p class="calendar-error" role="alert">{error}</p>
    {/if}
    {#if view === "list"}
      <div class="table-scroll-wrap">
        <table class="data-table">
          <thead>
            <tr>
              <th class="col-number">#</th>
              {@render sortHeader("date", "Date")}
              {@render sortHeader("time", "Time")}
              <th class="col-customer">Customer</th>
              <th class="col-service">Service</th>
              <th class="col-booked">Booked on</th>
              <th class="col-order">Service order</th>
              <th class="col-action" aria-label="Actions"></th>
            </tr>
          </thead>

          <tbody>
            {#each visible as r (r.appointment.id)}
              <tr>
                <td>{appointmentNumber(r)}</td>
                <td>
                  <span class="cell-primary-text">
                    {dayLabel(r.appointment.dateOccurring)}
                  </span>
                </td>
                <td>{r.appointment.timeOccurring}</td>
                <td>{r.customerName ?? "—"}</td>
                <td>{r.serviceName ?? "—"}</td>
                <td>{r.appointment.dateTaken}</td>
                <td>
                  {#if r.appointment.serviceOrderId !== null}
                    <a
                      class="order-link"
                      href="/ServiceOrder/Edit?id={r.appointment
                        .serviceOrderId}">SO #{r.appointment.serviceOrderId}</a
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
                <td colspan="8" class="cell-sub-text">
                  {loading ? "Loading…" : error ? "—" : "No appointments."}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      {#if view === "month"}
        <MonthView
          {byDate}
          {anchor}
          {today}
          selectedId={selected?.row.appointment.id ?? null}
          onselect={(row, box) => (selected = { row, box })}
          onmore={showWeekOf}
        />
      {:else}
        <WeekView
          {byDate}
          {anchor}
          selectedId={selected?.row.appointment.id ?? null}
          onselect={(row, box) => (selected = { row, box })}
        />
      {/if}
    {/if}
  </div>
</section>

{#if selected}
  <AppointmentPopover
    row={selected.row}
    anchor={selected.box}
    onclose={() => (selected = null)}
  />
{/if}

{#if deleting}
  <ConfirmDialog
    title="Delete appointment {appointmentNumber(deleting)}?"
    confirmLabel="Delete"
    busy={deleteBusy}
    onconfirm={deleteAppointment}
    oncancel={() => (deleting = null)}
  >
    <AppointmentDetails row={deleting} />
    <p class="delete-warning">This can't be undone.</p>
  </ConfirmDialog>
{/if}

<style>
  .appointments-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    background: var(--bg-page, #eef2f6);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }

  .appointments-header h1 {
    margin: 0;
    font-size: var(--text-xl, 22px);
    color: var(--text-title, #0f172a);
  }

  .appointments-toolbar {
    flex-wrap: wrap;
  }
  .appointments-toolbar :global(.search-input-wrapper) {
    flex: 0 1 260px;
    min-width: 0;
  }

  /* Calendar fills page height under toolbar. */
  .appointments-card.calendar {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .period-label {
    margin: 0 8px 0 0;
    font-size: 20px;
    font-weight: 600;
    color: var(--text-title, #0f172a);
  }
  .period-nav {
    display: flex;
    gap: 6px;
  }
  .calendar-error {
    margin: 0;
    padding: 8px 16px;
    font-size: var(--text-sm, 13px);
    color: var(--status-critical, #dc2626);
  }

  .appointments-card :global(.data-table) {
    table-layout: fixed;
  }
  .appointments-card :global(.data-table td) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .col-number {
    width: 6%;
  }
  .col-date {
    width: 15%;
  }
  .col-time {
    width: 6%;
  }
  .col-customer {
    width: 15%;
  }
  .col-service {
    width: 23%;
  }
  .col-booked {
    width: 10%;
  }
  .col-order {
    width: 12%;
  }
  .col-action {
    width: 13%;
    text-align: right;
  }

  .delete-warning {
    padding-top: 12px;
    font-weight: bold;
  }

  /* Sortable header: looks like other headers until active. */
  .sort-btn {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .sort-btn:focus-visible {
    outline: 2px solid var(--accent-primary, #2563eb);
    outline-offset: 2px;
  }
  .sort-btn.active {
    color: var(--accent-primary, #2563eb);
  }
  .sort-arrow {
    font-size: 9px;
  }

  .order-link {
    font-weight: 600;
    color: var(--accent-primary, #2563eb);
    text-decoration: none;
  }
  .order-link:hover {
    text-decoration: underline;
  }
</style>
