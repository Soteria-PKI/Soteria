<!--
  @component

  Asks for an optional reason before rejecting an appointment, on the
  [appointments page](../../pages/AppointmentsPage.svelte). The reason is shown to the customer
  on the tracking page and through the desktop app.

  @example
  ```svelte
  <RejectAppointmentDialog bind:open appointment={rejectedAppointment} onConfirm={reject} />
  ```
-->

<script lang="ts">
  import { Button, Dialog, TextFieldMultiline } from "m3-svelte";
  import type { Appointment } from "../../lib/types/Appointment";

  interface Props {
    open: boolean;
    /** The appointment to reject; the dialog shows nothing without one. */
    appointment: Appointment | null;
    /** Called with the reason (possibly empty) when the rejection is confirmed. */
    onConfirm: (appointment: Appointment, reason: string) => void;
  }

  let { open = $bindable(), appointment, onConfirm }: Props = $props();

  let reason = $state("");

  const formId = $props.id();

  function confirm(event: SubmitEvent) {
    event.preventDefault();
    if (appointment === null) return;

    onConfirm(appointment, reason);
    reason = "";
    open = false;
  }
</script>

<Dialog headline="Reject this appointment?" bind:open>
  {#if appointment}
    <form id={formId} class="RejectAppointmentDialog" onsubmit={confirm}>
      <p>
        {appointment.customerName} asked for {appointment.serviceName} ({appointment.appointmentNumber}).
      </p>
      <TextFieldMultiline label="Reason (optional)" bind:value={reason} />
    </form>
  {/if}
  {#snippet buttons()}
    <Button variant="text" onclick={() => (open = false)}>Cancel</Button>
    <Button variant="filled" form={formId}>Reject</Button>
  {/snippet}
</Dialog>

<style lang="scss">
  .RejectAppointmentDialog {
    display: flex;
    flex-direction: column;
    gap: 1rem;

    p {
      margin: 0;
    }
  }
</style>
