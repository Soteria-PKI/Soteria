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
          {#if row.appointment.isNew}
            <span class="status-pill status-pill-awaiting status-pill-inline"
              >New</span
            >
          {/if}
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
          <span class="tooltip more-hint" role="tooltip" id="more-hint-{date}">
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
    min-height: var(--layout-calendar-min-height);
  }

  .month-day-name {
    padding: var(--space-8);
    font-size: var(--text-3xs);
    font-weight: var(--font-weight-regular);
    line-height: var(--line-height-normal);
    text-transform: uppercase;
    letter-spacing: var(--letter-spacing-caps);
    color: var(--text-muted);
    background: var(--surface-muted);
    border-bottom: var(--border-width) solid var(--border-color);
  }

  .month-day {
    min-width: 0;
    padding: var(--space-8) var(--space-6);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    border-right: var(--border-width) solid var(--border-color);
    border-bottom: var(--border-width) solid var(--border-color);
  }
  .month-day:nth-of-type(7n) {
    border-right: none;
  }
  .month-day.outside {
    background: var(--surface-muted);
  }
  .month-day.outside .month-date {
    color: var(--text-muted);
    font-weight: var(--font-weight-regular);
  }

  .month-date {
    align-self: flex-start;
    min-width: var(--calendar-today-size);
    height: var(--calendar-today-size);
    margin-bottom: var(--space-2);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-semibold);
    color: var(--text-title);
  }
  .month-date.today {
    border-radius: var(--radius-full);
    background: var(--accent-primary);
    color: var(--text-on-accent);
  }

  /* No "all: unset" on buttons: it would remove shared focus outline. */
  .entry {
    box-sizing: border-box;
    width: 100%;
    margin: 0;
    padding: var(--space-2) var(--space-6);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    cursor: pointer;
    font-size: var(--text-2xs);
    font-weight: var(--font-weight-medium);
    line-height: var(--line-height-normal);
    color: var(--accent-primary);
    background: var(--accent-subtle);
    border: none;
    border-left: var(--border-width-status) solid var(--accent-primary);
    border-radius: var(--radius-md);
  }
  .entry.selected {
    color: var(--text-on-accent);
    background: var(--accent-primary);
  }

  .more-wrap {
    position: relative;
    align-self: flex-start;
  }
  .more {
    margin: 0;
    padding: 0;
    border: none;
    background: none;
    cursor: pointer;
    font-size: var(--text-3xs);
    font-weight: var(--font-weight-medium);
    line-height: var(--line-height-normal);
    color: var(--accent-primary);
  }
  .more:hover {
    text-decoration: underline;
  }

  /* Hint only over "+N more" (approved in Figma). */
  .more-hint {
    position: absolute;
    top: calc(100% + var(--space-6));
    left: calc(-1 * var(--space-8));
    visibility: hidden;
  }
  .more:hover + .more-hint,
  .more:focus-visible + .more-hint {
    visibility: visible;
  }
</style>
