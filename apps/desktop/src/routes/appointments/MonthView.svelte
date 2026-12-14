<script lang="ts">
  // Month view of Appointments page (SS-246): weeks from Sunday, up to 3
  // entries per day, then "+N more" to week view of that day.
  import { entryLabel, monthWeeks } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";

  let {
    byDate,
    anchor,
    today,
    selectedId,
    onselect,
    onmore,
  }: {
    /** Appointments of each date, sorted by time. */
    byDate: Map<string, AppointmentRow[]>;
    /** A date in shown month. */
    anchor: string;
    today: string;
    selectedId: number | null;
    onselect: (row: AppointmentRow, box: DOMRect) => void;
    onmore: (date: string) => void;
  } = $props();

  const SHOWN = 3;
  const DAY_NAMES = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

  const weeks = $derived(monthWeeks(anchor));
  const month = $derived(anchor.slice(0, 7));
</script>

<div class="month" style:grid-template-rows="auto repeat({weeks.length}, 1fr)">
  {#each DAY_NAMES as name (name)}
    <div class="month-day-name">{name}</div>
  {/each}

  {#each weeks.flat() as date (date)}
    {@const entries = byDate.get(date) ?? []}
    <div class={["month-day", { outside: !date.startsWith(month) }]}>
      <span class={["month-date", { today: date === today }]}>
        {Number(date.slice(8))}
      </span>
      {#each entries.slice(0, SHOWN) as row (row.appointment.id)}
        <button
          type="button"
          class={["entry", { selected: row.appointment.id === selectedId }]}
          onclick={(e) => {
            e.stopPropagation();
            onselect(row, e.currentTarget.getBoundingClientRect());
          }}
        >
          {entryLabel(row)}
        </button>
      {/each}
      {#if entries.length > SHOWN}
        <span class="more-wrap">
          <button
            type="button"
            class="more"
            aria-describedby="more-hint-{date}"
            onclick={() => onmore(date)}
          >
            +{entries.length - SHOWN} more
          </button>
          <span class="more-hint" role="tooltip" id="more-hint-{date}">
            See all appointments for this day in week view
          </span>
        </span>
      {/if}
    </div>
  {/each}
</div>

<style>
  .month {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    min-height: 600px;
    border-top: 1px solid var(--border-color, #e2e8f0);
  }

  .month-day-name {
    padding: 8px;
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted, #64748b);
    background: var(--surface-sidebar, #f8fafc);
    border-bottom: 1px solid var(--border-color, #e2e8f0);
  }

  .month-day {
    min-width: 0;
    padding: 8px 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-right: 1px solid var(--border-color, #e2e8f0);
    border-bottom: 1px solid var(--border-color, #e2e8f0);
  }
  .month-day:nth-of-type(7n) {
    border-right: none;
  }
  .month-day.outside {
    background: var(--surface-sidebar, #f8fafc);
  }
  .month-day.outside .month-date {
    color: var(--text-muted, #64748b);
    font-weight: 400;
  }

  .month-date {
    align-self: flex-start;
    min-width: 20px;
    height: 20px;
    margin-bottom: 2px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-title, #0f172a);
  }
  .month-date.today {
    border-radius: 50%;
    background: var(--accent-primary, #2563eb);
    color: var(--text-on-accent, #ffffff);
  }

  .entry {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    padding: 2px 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
    font-size: 11px;
    font-weight: 500;
    color: var(--accent-primary, #2563eb);
    background: var(--accent-subtle, #eff6ff);
    border-left: 3px solid var(--accent-primary, #2563eb);
    border-radius: 2px;
  }
  .entry.selected {
    color: var(--text-on-accent, #ffffff);
    background: var(--accent-primary, #2563eb);
  }
  .entry:focus-visible,
  .more:focus-visible {
    outline: 2px solid var(--accent-primary, #2563eb);
    outline-offset: 1px;
  }

  .more-wrap {
    position: relative;
    align-self: flex-start;
  }
  .more {
    all: unset;
    cursor: pointer;
    font-size: 10px;
    font-weight: 500;
    color: var(--accent-primary, #2563eb);
  }
  .more:hover {
    text-decoration: underline;
  }

  /* Hint only over "+N more" (approved in Figma). */
  .more-hint {
    position: absolute;
    top: calc(100% + 6px);
    left: -8px;
    z-index: 10;
    padding: 4px 8px;
    white-space: nowrap;
    font-size: 11px;
    color: var(--text-on-accent, #ffffff);
    background: var(--text-title, #0f172a);
    border-radius: 4px;
    visibility: hidden;
  }
  .more:hover + .more-hint,
  .more:focus-visible + .more-hint {
    visibility: visible;
  }
</style>
