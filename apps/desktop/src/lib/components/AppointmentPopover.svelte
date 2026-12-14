<script lang="ts">
  // Details of one appointment next to its calendar entry (month and week
  // views, SS-246). ✕, Escape or a click outside closes it.
  import { appointmentNumber } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";
  import AppointmentDetails from "./AppointmentDetails.svelte";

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
  <AppointmentDetails {row} />

  {#if row.appointment.serviceOrderId !== null}
    <div class="popover-foot">
      <a
        class="popover-link"
        href="/ServiceOrder/Edit?id={row.appointment.serviceOrderId}"
        >Open service order →</a
      >
    </div>
  {/if}
</div>

<style>
  .appointment-popover {
    position: fixed;
    z-index: 20;
    box-sizing: border-box;
    padding: 14px 16px;
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(15, 23, 42, 0.14);
    font-size: var(--text-sm);
    color: var(--text-title);
  }

  .popover-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 6px;
  }
  .popover-head h2 {
    margin: 0;
    font-size: var(--text-base);
    font-weight: 600;
  }
  .popover-close {
    all: unset;
    cursor: pointer;
    padding: 2px 4px;
    font-size: 12px;
    color: var(--text-muted);
  }
  .popover-close:focus-visible,
  .popover-link:focus-visible {
    outline: 2px solid var(--accent-primary);
    outline-offset: 2px;
  }

  .popover-foot {
    margin-top: 10px;
    padding-top: 10px;
    border-top: var(--border-width) solid var(--border-color);
  }

  .popover-link {
    font-weight: 500;
    color: var(--accent-primary);
    text-decoration: none;
  }
  .popover-link:hover {
    text-decoration: underline;
  }
</style>
