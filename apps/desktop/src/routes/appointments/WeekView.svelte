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
    min-height: 600px;
    border-top: 1px solid var(--border-color, #e2e8f0);
  }

  .week-head,
  .week-body {
    display: grid;
    grid-template-columns: 48px repeat(7, minmax(0, 1fr));
  }

  .week-head {
    background: var(--surface-sidebar, #f8fafc);
    border-bottom: 1px solid var(--border-color, #e2e8f0);
  }
  .week-day-name {
    padding: 8px 6px;
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted, #64748b);
  }

  .week-body {
    flex: 1;
  }

  .week-hours {
    display: grid;
    grid-template-rows: repeat(24, 1fr);
    background: var(--surface-sidebar, #f8fafc);
  }
  .week-hours span {
    padding: 4px 6px 0;
    font-size: 9px;
    color: var(--text-muted, #64748b);
  }

  /* One line for each hour, drawn as background. */
  .week-day {
    position: relative;
    min-width: 0;
    border-left: 1px solid var(--border-color, #e2e8f0);
    background: repeating-linear-gradient(
      to bottom,
      transparent 0,
      transparent calc(100% / 24 - 1px),
      var(--border-color, #e2e8f0) calc(100% / 24 - 1px),
      var(--border-color, #e2e8f0) calc(100% / 24)
    );
  }

  .entry {
    all: unset;
    position: absolute;
    box-sizing: border-box;
    min-height: 16px;
    padding: 2px 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
    font-size: 10px;
    font-weight: 500;
    color: var(--accent-primary, #2563eb);
    background: var(--accent-subtle, #eff6ff);
    border-left: 3px solid var(--accent-primary, #2563eb);
    border-right: 2px solid var(--surface-main, #ffffff);
  }
  .entry.selected {
    z-index: 1;
    color: var(--text-on-accent, #ffffff);
    background: var(--accent-primary, #2563eb);
  }
  .entry:focus-visible {
    outline: 2px solid var(--accent-primary, #2563eb);
    outline-offset: 1px;
  }
</style>
