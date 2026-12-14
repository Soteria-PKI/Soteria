<script lang="ts">
  // Time, customer, contact and service of one appointment. Calendar popover
  // (SS-246) and delete dialog (SS-248) both show it.
  import { contactLines, dayLabel, timeRange } from "$lib/appointments";
  import type { AppointmentRow } from "$lib/types/AppointmentRow";

  let { row }: { row: AppointmentRow } = $props();

  const contact = $derived(contactLines(row));
</script>

<p class="details-when">
  {dayLabel(row.appointment.dateOccurring)} · {timeRange(
    row.appointment.timeOccurring,
    row.duration,
  )}
</p>

<dl class="details-list">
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

<style>
  /* Details list (C19): when line, divider, then label and value pairs. */
  .details-when {
    margin: 0;
    padding-bottom: var(--space-10);
    border-bottom: var(--border-width) solid var(--border-color);
  }

  .details-list {
    margin: var(--space-10) 0 0;
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-title);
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
</style>
