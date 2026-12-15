<!--
  @component

  Lets a customer find their appointment with its number and the email they booked with, see
  whether it was approved, and cancel it. Shown by `App.svelte` for
  [`Route.Tracking`](../../lib/router/Route.ts); a `?number=` in the URL fills in the number, as
  the booking confirmation does.
-->

<script lang="ts">
  import { Button, TextField, snackbar } from "m3-svelte";
  import { onMount } from "svelte";
  import { cancelAppointment, lookUpAppointment } from "../../lib/api/public_api";
  import { errorMessage } from "../../lib/format/error_message";
  import { trackingPrefill } from "../../lib/state/tracking_prefill.svelte";
  import CancelAppointmentDialog from "../../components/customer/CancelAppointmentDialog.svelte";
  import RequestStatusCard from "../../components/customer/RequestStatusCard.svelte";
  import type { AppointmentLookup } from "../../lib/types/AppointmentLookup";
  import type { AppointmentRequestResult } from "../../lib/types/AppointmentRequestResult";

  let appointmentNumber = $state(
    new URLSearchParams(window.location.search).get("number") ?? "",
  );
  let email = $state(trackingPrefill.email);
  let appointment = $state<AppointmentRequestResult | null>(null);
  let lookupError = $state<string | null>(null);
  let isSearching = $state(false);
  let isCancelling = $state(false);
  let isCancelDialogOpen = $state(false);

  const areFieldsFilled = $derived(
    appointmentNumber.trim() !== "" && email.trim() !== "",
  );

  /** What found `appointment`, reused to cancel it even if the fields were edited since. */
  let lastLookup: AppointmentLookup | null = null;

  onMount(() => {
    if (!areFieldsFilled) return;

    search();
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();

    await search();
  }

  async function search() {
    const lookup: AppointmentLookup = { appointmentNumber, email };
    isSearching = true;

    try {
      appointment = await lookUpAppointment(lookup);
      lastLookup = lookup;
      lookupError = null;
    } catch (error) {
      appointment = null;
      lookupError = errorMessage(error);
    } finally {
      isSearching = false;
    }
  }

  async function cancel() {
    if (lastLookup === null) return;

    isCancelling = true;

    try {
      appointment = await cancelAppointment(lastLookup);
      snackbar("Your appointment is cancelled.");
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
    } finally {
      isCancelling = false;
    }
  }
</script>

<section class="TrackingPage">
  <h1>Track my appointment</h1>
  <p class="intro">
    Enter the number you received when booking and the email you booked with.
  </p>

  <form onsubmit={submit}>
    <TextField
      label="Appointment number"
      placeholder="RDV-000001"
      required
      bind:value={appointmentNumber}
    />
    <TextField
      label="Email"
      type="email"
      autocomplete="email"
      required
      bind:value={email}
    />
    <Button variant="filled" disabled={!areFieldsFilled || isSearching}>
      Find
    </Button>
  </form>

  {#if lookupError}
    <p class="error" role="alert">{lookupError}</p>
  {:else if appointment}
    <RequestStatusCard
      {appointment}
      {isCancelling}
      onCancel={() => (isCancelDialogOpen = true)}
    />
  {/if}
</section>

{#if appointment}
  <CancelAppointmentDialog
    bind:open={isCancelDialogOpen}
    appointmentNumber={appointment.appointmentNumber}
    onConfirm={cancel}
  />
{/if}

<style lang="scss">
  .TrackingPage {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;

    h1 {
      @apply --m3-headline-medium;
      margin: 0;
    }
  }

  .intro {
    margin: 0;
    color: var(--m3c-on-surface-variant);
  }

  form {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr));
    align-items: center;
    gap: 1rem;
  }

  .error {
    margin: 0;
    color: var(--m3c-error);
  }
</style>
