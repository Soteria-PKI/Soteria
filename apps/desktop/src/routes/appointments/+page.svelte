<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import {
    appointmentNumber,
    byDateTime,
    dayLabel,
    toIso,
  } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";

  type View = "list" | "calendar";
  type Filter = "upcoming" | "past" | "all";
  type SortKey = "date" | "time";

  const VIEW_KEY = "appointments.view";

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

  // Last view is a convenience only: storage can be missing or blocked.
  function setView(next: View) {
    view = next;
    try {
      localStorage.setItem(VIEW_KEY, next);
    } catch {
      // Keep view for this visit only.
    }
  }

  onMount(async () => {
    try {
      if (localStorage.getItem(VIEW_KEY) === "calendar") view = "calendar";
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

  const today = toIso(new Date());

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

  <div class="appointments-card data-table-container">
    <div class="table-toolbar appointments-toolbar">
      <div class="status-filter-bar" role="group" aria-label="View">
        <button
          type="button"
          class={["filter-btn", { active: view === "list" }]}
          onclick={() => setView("list")}>List</button
        >
        <button
          type="button"
          class={["filter-btn", { active: view === "calendar" }]}
          onclick={() => setView("calendar")}>Calendar</button
        >
      </div>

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
              </tr>
            {:else}
              <tr>
                <td colspan="7" class="cell-sub-text">
                  {loading ? "Loading…" : (error ?? "No appointments.")}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </div>
</section>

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

  /* Sortable header: looks like other headers until active. */
  .sort-btn {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .sort-btn:focus-visible {
    outline: 2px solid var(--brand-primary, #2563eb);
    outline-offset: 2px;
  }
  .sort-btn.active {
    color: var(--brand-primary, #2563eb);
  }
  .sort-arrow {
    font-size: 9px;
  }

  .order-link {
    font-weight: 600;
    color: var(--brand-primary, #2563eb);
    text-decoration: none;
  }
  .order-link:hover {
    text-decoration: underline;
  }
</style>
