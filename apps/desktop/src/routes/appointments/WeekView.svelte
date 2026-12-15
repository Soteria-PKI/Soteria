<script lang="ts">
  // Week view of Appointments page (SS-246): Sunday to Saturday, fixed
  // 00:00–24:00 grid. Each entry sits at its time, as tall as its duration;
  // overlapping entries share width of their day.
  import {
    entryLabel,
    lanes,
    minutesOf,
    parseIso,
    weekDays,
  } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";

  let {
    byDate,
    anchor,
    selectedId,
    onselect,
  }: {
    /** Appointments of each date, sorted by time. */
    byDate: Map<string, AppointmentRow[]>;
    /** A date in shown week. */
    anchor: string;
    selectedId: number | null;
    onselect: (row: AppointmentRow, box: DOMRect) => void;
  } = $props();

  const DAY = 24 * 60;
  const DAY_NAMES = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const HOURS = Array.from({ length: 24 }, (_, h) => h);

  const days = $derived(
    weekDays(anchor).map((date) => {
      const rows = byDate.get(date) ?? [];
      const spans = rows.map((row) => {
        const start = minutesOf(row.appointment.timeOccurring);
        return { start, end: Math.min(DAY, start + row.duration) };
      });
      const places = lanes(spans);
      return {
        date,
        entries: rows.map((row, i) => ({ row, ...spans[i], ...places[i] })),
      };
    }),
  );

  const percent = (minutes: number) => `${(minutes / DAY) * 100}%`;
</script>

<div class="week">
  <div class="week-head">
    <span></span>
    {#each days as { date } (date)}
      <span class="week-day-name">
        {DAY_NAMES[parseIso(date).getDay()]}
        {Number(date.slice(8))}
      </span>
    {/each}
  </div>

  <div class="week-body">
    <div class="week-hours">
      {#each HOURS as hour (hour)}
        <span>{String(hour).padStart(2, "0")}:00</span>
      {/each}
    </div>

    {#each days as { date, entries } (date)}
      <div class="week-day">
        {#each entries as entry (entry.row.appointment.id)}
          <button
            type="button"
            class={[
              "entry",
              { selected: entry.row.appointment.id === selectedId },
            ]}
            style:top={percent(entry.start)}
            style:height={percent(entry.end - entry.start)}
            style:left="calc({entry.lane} * 100% / {entry.lanes})"
            style:width="calc(100% / {entry.lanes})"
            onclick={(e) => {
              e.stopPropagation();
              onselect(entry.row, e.currentTarget.getBoundingClientRect());
            }}
          >
            {#if entry.row.appointment.isNew}
              <span class="status-pill status-pill-awaiting status-pill-inline"
                >New</span
              >
            {/if}
            {entryLabel(entry.row)}
          </button>
        {/each}
      </div>
    {/each}
  </div>
</div>

<style>
  .week {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: var(--layout-calendar-min-height);
  }

  .week-head,
  .week-body {
    display: grid;
    grid-template-columns: var(--calendar-hour-col-width) repeat(
        7,
        minmax(0, 1fr)
      );
  }

  .week-head {
    background: var(--surface-muted);
    border-bottom: var(--border-width) solid var(--border-color);
  }
  .week-day-name {
    padding: var(--space-8) var(--space-6);
    font-size: var(--text-3xs);
    font-weight: var(--font-weight-regular);
    line-height: var(--line-height-normal);
    text-transform: uppercase;
    letter-spacing: var(--letter-spacing-caps);
    color: var(--text-muted);
  }

  .week-body {
    flex: 1;
  }

  .week-hours {
    display: grid;
    grid-template-rows: repeat(24, 1fr);
    background: var(--surface-muted);
  }
  .week-hours span {
    padding: var(--space-4) var(--space-6) 0;
    font-size: var(--text-3xs);
    line-height: var(--line-height-normal);
    color: var(--text-muted);
  }

  /* One line for each hour, drawn as background. */
  .week-day {
    position: relative;
    min-width: 0;
    border-left: var(--border-width) solid var(--border-color);
    background: repeating-linear-gradient(
      to bottom,
      transparent 0,
      transparent calc(100% / 24 - var(--border-width)),
      var(--border-color) calc(100% / 24 - var(--border-width)),
      var(--border-color) calc(100% / 24)
    );
  }

  /* No "all: unset" on buttons: it would remove shared focus outline. Right
     edge keeps a gap between side-by-side entries. */
  .entry {
    position: absolute;
    box-sizing: border-box;
    min-height: var(--calendar-entry-min-height);
    margin: 0;
    padding: var(--space-2) var(--space-6);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    cursor: pointer;
    font-size: var(--text-3xs);
    font-weight: var(--font-weight-medium);
    line-height: var(--line-height-normal);
    color: var(--accent-primary);
    background: var(--accent-subtle);
    border: none;
    border-left: var(--border-width-status) solid var(--accent-primary);
    border-right: var(--space-2) solid var(--surface-main);
    border-radius: var(--radius-md);
  }
  .entry.selected {
    z-index: var(--z-raised);
    color: var(--text-on-accent);
    background: var(--accent-primary);
  }
</style>
