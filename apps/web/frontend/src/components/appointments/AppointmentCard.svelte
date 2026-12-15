<!--
  @component

  Shows an appointment request on the [appointments page](../../pages/AppointmentsPage.svelte): its
  service, time and customer, how it was decided, and buttons to approve or reject it while it is
  pending.

  @example
  ```svelte
  <AppointmentCard {appointment} isBusy={false} onApprove={approve} onReject={openRejection} />
  ```
-->

<script lang="ts">
  import { Button, Card } from "m3-svelte";
  import { AppointmentStatus } from "../../lib/enums/AppointmentStatus";
  import { formatDateTime, formatTime } from "../../lib/format/date_format";
  import AppointmentDecision from "./AppointmentDecision.svelte";
  import AppointmentStatusBadge from "./AppointmentStatusBadge.svelte";
  import type { Appointment } from "../../lib/types/Appointment";

  interface Props {
    appointment: Appointment;
    /** Whether a decision on this appointment is being sent, which disables its buttons. */
    isBusy: boolean;
    onApprove: (appointment: Appointment) => void;
    onReject: (appointment: Appointment) => void;
  }

  const { appointment, isBusy, onApprove, onReject }: Props = $props();

  const isPending = $derived(appointment.status === AppointmentStatus.Pending);
</script>

<Card variant="outlined">
  <article class="AppointmentCard">
    <header>
      <h3>{appointment.serviceName}</h3>
      <AppointmentStatusBadge status={appointment.status} />
    </header>

    <p class="when">
      {formatDateTime(appointment.dateOccurring)} – {formatTime(
        appointment.dateEnding,
      )}
    </p>

    <dl>
      <dt>Customer</dt>
      <dd>{appointment.customerName}</dd>
      <dt>Contact</dt>
      <dd>
        <a href="mailto:{appointment.customerEmail}"
          >{appointment.customerEmail}</a
        >
        {#if appointment.customerPhoneNumber}
          · {appointment.customerPhoneNumber}
        {/if}
      </dd>
      <dt>Request</dt>
      <dd>
        {appointment.appointmentNumber}, sent {formatDateTime(
          appointment.dateTaken,
        )}
      </dd>
    </dl>

    {#if isPending}
      <div class="actions">
        <Button
          variant="text"
          disabled={isBusy}
          onclick={() => onReject(appointment)}>Reject</Button
        >
        <Button
          variant="filled"
          disabled={isBusy}
          onclick={() => onApprove(appointment)}>Approve</Button
        >
      </div>
    {:else}
      <AppointmentDecision {appointment} />
    {/if}
  </article>
</Card>

<style lang="scss">
  .AppointmentCard {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;

    header {
      display: flex;
      align-items: baseline;
      justify-content: space-between;
      gap: 1rem;
    }

    h3 {
      @apply --m3-title-medium;
      margin: 0;
    }

    .when {
      @apply --m3-body-large;
      margin: 0;
    }

    dl {
      @apply --m3-body-medium;
      display: grid;
      grid-template-columns: auto 1fr;
      gap: 0.25rem 1rem;
      margin: 0;
      color: var(--m3c-on-surface-variant);
    }

    dd {
      margin: 0;
    }

    a {
      color: var(--m3c-primary);
    }

    .actions {
      display: flex;
      justify-content: flex-end;
      gap: 0.5rem;
    }
  }
</style>
