<script lang="ts">
  // Details of one appointment next to its calendar entry (month and week
  // views, SS-246). Close button, Escape or a click outside closes it.
  import {
    appointmentNumber,
    orderHref,
    type AppointmentsView,
  } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";
  import AppointmentDetails from "./AppointmentDetails.svelte";
  import Icon from "./Icon.svelte";

  let {
    row,
    anchor,
    view,
    date,
    onclose,
  }: {
    row: AppointmentRow;
    /** Screen box of clicked entry. */
    anchor: DOMRect;
    /** View and shown date, for back link of service order page. */
    view: AppointmentsView;
    date: string;
    onclose: () => void;
  } = $props();

  // Same values as --layout-popover-width and --space-8.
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
>
  <div class="popover-head">
    <h2 id="appointment-popover-title">
      Appointment {appointmentNumber(row)}
    </h2>
    <button
      type="button"
      class="icon-btn icon-btn-ghost icon-btn-xs"
      aria-label="Close"
      onclick={onclose}><Icon name="close" size="xs" /></button
    >
  </div>
  <AppointmentDetails {row} />

  {#if row.appointment.serviceOrderId !== null}
    <div class="popover-foot">
      <a
        class="order-link popover-link"
        href={orderHref(row.appointment.serviceOrderId, view, date)}
        >Open service order <Icon name="arrow-right" size="sm" /></a
      >
    </div>
  {/if}
</div>

<style>
  .appointment-popover {
    position: fixed;
    z-index: var(--z-popover);
    box-sizing: border-box;
    width: var(--layout-popover-width);
    padding: var(--space-16);
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg);
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
  }

  .popover-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-8);
    margin-bottom: var(--space-6);
  }
  /* title/base */
  .popover-head h2 {
    margin: 0;
    font-size: var(--text-base);
    font-weight: var(--font-weight-bold);
    line-height: var(--line-height-tight);
  }

  .popover-foot {
    margin-top: var(--space-10);
    padding-top: var(--space-10);
    border-top: var(--border-width) solid var(--border-color);
  }

  /* Inline link with trailing icon. */
  .popover-link {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }
</style>
