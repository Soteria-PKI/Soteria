<!--
  @component

  Asks the customer to confirm before cancelling their appointment, on the
  [tracking page](../../pages/customer/TrackingPage.svelte). A cancellation can't be undone.

  @example
  ```svelte
  <CancelAppointmentDialog bind:open appointmentNumber="RDV-000001" onConfirm={cancel} />
  ```
-->

<script lang="ts">
  import { Button, Dialog } from "m3-svelte";

  interface Props {
    open: boolean;
    appointmentNumber: string;
    onConfirm: () => void;
  }

  let { open = $bindable(), appointmentNumber, onConfirm }: Props = $props();

  function confirm() {
    open = false;
    onConfirm();
  }
</script>

<Dialog headline="Cancel this appointment?" bind:open>
  <p class="CancelAppointmentDialog">
    Appointment {appointmentNumber} will be cancelled and its time given to others. This can't be
    undone.
  </p>
  {#snippet buttons()}
    <Button variant="text" onclick={() => (open = false)}>Keep it</Button>
    <Button variant="filled" onclick={confirm}>Cancel appointment</Button>
  {/snippet}
</Dialog>

<style lang="scss">
  .CancelAppointmentDialog {
    margin: 0;
  }
</style>
