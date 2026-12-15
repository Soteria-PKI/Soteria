<!--
  @component

  Says who approved or rejected an appointment and when, with the rejection's reason, or that the
  customer cancelled it. Shown at the bottom of an [`AppointmentCard`](./AppointmentCard.svelte)
  once it isn't pending.
-->

<script lang="ts">
  import { AppointmentStatus } from "../../lib/enums/AppointmentStatus";
  import { formatDateTime } from "../../lib/format/date_format";
  import { appointmentStatusLabel } from "../../lib/format/labels";
  import type { Appointment } from "../../lib/types/Appointment";

  interface Props {
    /** An approved, rejected or cancelled appointment. */
    appointment: Appointment;
  }

  const { appointment }: Props = $props();

  const isCancelled = $derived(
    appointment.status === AppointmentStatus.Cancelled,
  );
</script>

{#if isCancelled}
  <p class="AppointmentDecision">
    Cancelled by the customer
    {#if appointment.decidedByUsername}
      after {appointment.decidedByUsername} approved it
    {/if}
  </p>
{:else}
  <p class="AppointmentDecision">
    {appointmentStatusLabel(appointment.status)}
    {#if appointment.decidedByUsername}
      by {appointment.decidedByUsername}
    {/if}
    {#if appointment.decidedAt}
      on {formatDateTime(appointment.decidedAt)}
    {/if}
    {#if appointment.rejectionReason}
      <br />
      Reason: {appointment.rejectionReason}
    {/if}
  </p>
{/if}

<style lang="scss">
  .AppointmentDecision {
    @apply --m3-body-medium;
    margin: 0;
    color: var(--m3c-on-surface-variant);
  }
</style>
