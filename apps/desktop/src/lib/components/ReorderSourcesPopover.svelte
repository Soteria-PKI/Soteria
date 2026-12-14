<script lang="ts">
  // Sources of predicted numbers of one reorder row (SS-263, mockup
  // 256:7362): needs, open orders and calculation. Same look and placing as
  // AppointmentPopover. Close button, Escape or a click outside closes it.
  import {
    calculationText,
    needDateText,
    needLabel,
    orderDateText,
    orderLabel,
    orderStatus,
  } from "$lib/reorderList";
  import type { ReorderRow } from "$lib/types/ReorderRow";
  import Icon from "./Icon.svelte";

  let {
    row,
    anchor,
    onclose,
  }: {
    row: ReorderRow;
    /** Screen box of clicked info button. */
    anchor: DOMRect;
    onclose: () => void;
  } = $props();

  // Same values as --layout-popover-width and --space-8.
  const WIDTH = 240;
  const GAP = 8;

  let element: HTMLDivElement | undefined = $state();
  let height = $state(0);
  let windowWidth = $state(0);
  let windowHeight = $state(0);

  // Right of button if it fits, else left of it; kept inside window.
  const left = $derived(
    anchor.right + GAP + WIDTH <= windowWidth
      ? anchor.right + GAP
      : Math.max(GAP, anchor.left - GAP - WIDTH),
  );
  const top = $derived(
    Math.max(GAP, Math.min(anchor.top, windowHeight - height - GAP)),
  );

  // Position comes from button box at click time, so close when page
  // scrolls (capture: scrolls of inner elements too).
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
  class="sources-popover"
  role="dialog"
  aria-labelledby="sources-popover-title"
  bind:this={element}
  bind:clientHeight={height}
  style:left="{left}px"
  style:top="{top}px"
>
  <div class="popover-head">
    <h2 id="sources-popover-title">{row.name}</h2>
    <button
      type="button"
      class="icon-btn icon-btn-ghost icon-btn-xs"
      aria-label="Close"
      onclick={onclose}><Icon name="close" size="xs" /></button
    >
  </div>

  <dl class="details-list">
    {#if row.needs.length > 0}
      <dt>Needs</dt>
      {#each row.needs as need (need.serviceOrderId)}
        <dd>
          <span class="source-label">{needLabel(need)}</span>
          <span class="source-sub">{needDateText(need)}</span>
        </dd>
      {/each}
    {/if}

    {#if row.openOrders.length > 0}
      <dt>On order</dt>
      {#each row.openOrders as order (order.purchaseOrderId)}
        {@const status = orderStatus(order)}
        <dd class="source-line">
          <span class="source-text">
            <span class="source-label">{orderLabel(order)}</span>
            <span class="source-sub">{orderDateText(order)}</span>
          </span>
          {#if status}
            <span class="status-text status-text-{status.tone}"
              >{status.text}</span
            >
          {/if}
        </dd>
      {/each}
    {/if}

    <dt>Calculation</dt>
    <dd>{calculationText(row)}</dd>
  </dl>
</div>

<style>
  /* Look of AppointmentPopover (SS-246). */
  .sources-popover {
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
    white-space: normal;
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
    overflow-wrap: anywhere;
  }

  /* Details list (C19), as in AppointmentDetails. */
  .details-list {
    margin: var(--space-10) 0 0;
  }

  /* label/caps-sm */
  dt {
    margin-top: var(--space-10);
    font-size: var(--text-3xs);
    font-weight: var(--font-weight-regular);
    line-height: var(--line-height-normal);
    text-transform: uppercase;
    letter-spacing: var(--letter-spacing-caps);
    color: var(--text-muted);
  }

  dt:first-child {
    margin-top: 0;
  }

  dd {
    margin: var(--space-2) 0 0;
    overflow-wrap: anywhere;
  }

  /* Source line (mockup): label over sub text, status text on right. */
  .source-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-8);
  }
  .source-text {
    min-width: 0;
  }
  .source-label,
  .source-sub {
    display: block;
  }
  .source-sub {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  /* Status text (S2) has no neutral tone: "extra" takes neutral pill text. */
  .status-text-neutral {
    color: var(--text-muted);
  }
</style>
