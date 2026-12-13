<script lang="ts">
  // Details of one appointment next to its calendar entry (month and week
  // views, SS-246). ✕, Escape or a click outside closes it.
  import {
    appointmentNumber,
    contactLines,
    dayLabel,
    timeRange,
  } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";

  let {
    row,
    anchor,
    onclose,
  }: {
    row: AppointmentRow;
    /** Screen box of clicked entry. */
    anchor: DOMRect;
    onclose: () => void;
  } = $props();

  const WIDTH = 240;
  const GAP = 8;

  let element: HTMLDivElement | undefined = $state();
  let height = $state(0);
  let windowWidth = $state(0);
  let windowHeight = $state(0);

  // Right of entry if it fits, else left of it; kept inside window.
  const left = $derived(
    anchor.right + GAP + WIDTH <= windowWidth
      ? anchor.right + GAP
      : Math.max(GAP, anchor.left - GAP - WIDTH),
  );
  const top = $derived(
    Math.max(GAP, Math.min(anchor.top, windowHeight - height - GAP)),
  );
  const contact = $derived(contactLines(row));

  // Position comes from entry box at click time, so close when page scrolls
  // (capture: scrolls of inner elements too).
  $effect(() => {
    document.addEventListener("scroll", onclose, true);
    return () => document.removeEventListener("scroll", onclose, true);
  });
</script>

<svelte:window
  bind:innerWidth={windowWidth}
  bind:innerHeight={windowHeight}
  onclick={(e) => {
    if (element && !element.contains(e.target as Node)) onclose();
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") onclose();
  }}
/>

<div
  class="appointment-popover"
  role="dialog"
  aria-labelledby="appointment-popover-title"
  bind:this={element}
  bind:clientHeight={height}
  style:left="{left}px"
  style:top="{top}px"
  style:width="{WIDTH}px"
>
  <div class="popover-head">
    <h2 id="appointment-popover-title">
      Appointment {appointmentNumber(row)}
    </h2>
    <button
      type="button"
      class="popover-close"
      aria-label="Close"
      onclick={onclose}>✕</button
    >
  </div>
  <p class="popover-when">
    {dayLabel(row.appointment.dateOccurring)} · {timeRange(
      row.appointment.timeOccurring,
      row.duration,
    )}
  </p>

  <dl>
    <dt>Customer</dt>
    <dd>{row.customerName ?? "—"}</dd>
    {#if contact.length > 0}
      <dt>Contact</dt>
      {#each contact as line, index (index)}
        <dd>{line}</dd>
      {/each}
    {/if}
    <dt>Service</dt>
    <dd>{row.serviceName ?? "—"}</dd>
  </dl>

  {#if row.appointment.serviceOrderId !== null}
    <a
      class="popover-link"
      href="/ServiceOrder/Edit?id={row.appointment.serviceOrderId}"
      >Open service order →</a
    >
  {/if}
</div>

<style>
  .appointment-popover {
    position: fixed;
    z-index: 20;
    box-sizing: border-box;
    padding: 14px 16px;
    background: var(--surface-main, #ffffff);
    border: 1px solid var(--border-color, #e2e8f0);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(15, 23, 42, 0.14);
    font-size: var(--text-sm, 13px);
    color: var(--text-title, #0f172a);
  }

  .popover-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .popover-head h2 {
    margin: 0;
    font-size: var(--text-base, 14px);
    font-weight: 600;
  }
  .popover-close {
    all: unset;
    cursor: pointer;
    padding: 2px 4px;
    font-size: 12px;
    color: var(--text-muted, #64748b);
  }
  .popover-close:focus-visible,
  .popover-link:focus-visible {
    outline: 2px solid var(--accent-primary, #2563eb);
    outline-offset: 2px;
  }

  .popover-when {
    margin: 6px 0 0;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border-color, #e2e8f0);
  }

  dl {
    margin: 10px 0;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border-color, #e2e8f0);
  }
  dt {
    margin-top: 10px;
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted, #64748b);
  }
  dt:first-child {
    margin-top: 0;
  }
  dd {
    margin: 2px 0 0;
    overflow-wrap: anywhere;
  }

  .popover-link {
    font-weight: 500;
    color: var(--accent-primary, #2563eb);
    text-decoration: none;
  }
  .popover-link:hover {
    text-decoration: underline;
  }
</style>
