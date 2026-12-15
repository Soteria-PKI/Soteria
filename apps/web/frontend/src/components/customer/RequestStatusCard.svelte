<!--
  @component

  Where a customer's appointment is at: its status, date and, when rejected, the reason, with a
  button to cancel it while that's still allowed. Shown on the
  [tracking page](../../pages/customer/TrackingPage.svelte) once the appointment is found.

  @example
  ```svelte
  <RequestStatusCard appointment={found} isCancelling={false} onCancel={openCancellation} />
  ```
-->

<script lang="ts">
  import { Button, Card } from "m3-svelte";
  import { AppointmentStatus } from "../../lib/enums/AppointmentStatus";
  import { isCancellable } from "../../lib/booking/is_cancellable";
  import { formatDateTime } from "../../lib/format/date_format";
  import AppointmentStatusBadge from "../appointments/AppointmentStatusBadge.svelte";
  import type { AppointmentRequestResult } from "../../lib/types/AppointmentRequestResult";

  interface Props {
    appointment: AppointmentRequestResult;
    /** Whether the cancellation is being sent, which disables the button. */
    isCancelling: boolean;
    onCancel: () => void;
  }

  const { appointment, isCancelling, onCancel }: Props = $props();

  const isCancelButtonShown = $derived(isCancellable(appointment, new Date()));
  const statusExplanation = $derived(explain(appointment.status));

  /** A sentence telling the customer what the status means for them. */
  function explain(status: `${AppointmentStatus}`): string {
    let explanation = "";
    switch (status) {
      case AppointmentStatus.Pending:
        explanation = "Our team hasn't reviewed your request yet.";
        break;
      case AppointmentStatus.Approved:
        explanation = "Your appointment is confirmed. See you then!";
        break;
      case AppointmentStatus.Rejected:
        explanation = "We can't take this appointment.";
        break;
      case AppointmentStatus.Cancelled:
        explanation = "You cancelled this appointment.";
        break;
    }

    return explanation;
  }
</script>

<Card variant="outlined">
  <article class="RequestStatusCard">
    <header>
      <h2>{appointment.appointmentNumber}</h2>
      <AppointmentStatusBadge status={appointment.status} />
    </header>

    <p class="when">{formatDateTime(appointment.dateOccurring)}</p>
    <p>{statusExplanation}</p>
    {#if appointment.rejectionReason}
      <p class="reason">Reason: {appointment.rejectionReason}</p>
    {/if}

    {#if isCancelButtonShown}
      <div class="actions">
        <Button variant="outlined" disabled={isCancelling} onclick={onCancel}
          >Cancel appointment</Button
        >
      </div>
    {/if}
  </article>
</Card>

<style lang="scss">
  .RequestStatusCard {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;

    header {
      display: flex;
      align-items: baseline;
      justify-content: space-between;
      gap: 1rem;
    }

    h2 {
      @apply --m3-title-large;
      margin: 0;
    }

    p {
      @apply --m3-body-large;
      margin: 0;
    }

    .reason {
      color: var(--m3c-on-surface-variant);
    }

    .actions {
      display: flex;
      justify-content: flex-end;
    }
  }
</style>
