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
  .details-when {
    margin: 0;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--border-color, #e2e8f0);
  }

  .details-list {
    margin: 10px 0 0;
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
</style>
