<!--
  @component

  Lets a customer request an appointment: they pick a service, a day and a time not already taken,
  and give their contact details. Shown by `App.svelte` for
  [`Route.Booking`](../../lib/router/Route.ts), the portal's home page.
-->

<script lang="ts">
  import { Button } from "m3-svelte";
  import { onMount } from "svelte";
  import {
    listBookableServices,
    listBusySlots,
    requestAppointment,
  } from "../../lib/api/public_api";
  import { ApiRequestError } from "../../lib/api/ApiRequestError";
  import {
    dayBounds,
    isSlotTaken,
    pickedMoment,
  } from "../../lib/booking/booking_time";
  import { ScheduleConflictKind } from "../../lib/enums/ScheduleConflictKind";
  import { errorMessage } from "../../lib/format/error_message";
  import { Route } from "../../lib/router/Route";
  import { router } from "../../lib/router/router.svelte";
  import { trackingPrefill } from "../../lib/state/tracking_prefill.svelte";
  import AppointmentTimePicker from "../../components/customer/AppointmentTimePicker.svelte";
  import BookingConfirmation from "../../components/customer/BookingConfirmation.svelte";
  import CustomerDetailsFields from "../../components/customer/CustomerDetailsFields.svelte";
  import ServicePicker from "../../components/customer/ServicePicker.svelte";
  import type { AppointmentRequest } from "../../lib/types/AppointmentRequest";
  import type { AppointmentRequestResult } from "../../lib/types/AppointmentRequestResult";
  import type { BusySlot } from "../../lib/types/BusySlot";
  import type { Service } from "../../lib/types/Service";

  let services = $state<Service[]>([]);
  let servicesError = $state<string | null>(null);
  let busySlots = $state<BusySlot[]>([]);
  let busySlotsError = $state<string | null>(null);
  let selectedServiceId = $state<number | null>(null);
  let result = $state<AppointmentRequestResult | null>(null);
  let bookingError = $state<string | null>(null);
  let date = $state("");
  let time = $state("");
  let name = $state("");
  let email = $state("");
  let phoneNumber = $state("");
  let isLoadingServices = $state(true);
  let isSending = $state(false);

  const selectedService = $derived(
    services.find((service) => service.id === selectedServiceId) ?? null,
  );
  const moment = $derived(pickedMoment(date, time));
  const isTimeTaken = $derived(
    moment !== null &&
      selectedService !== null &&
      isSlotTaken(moment, selectedService.durationMinutes, busySlots),
  );
  const isInThePast = $derived(moment !== null && moment <= new Date());
  const areDetailsFilled = $derived(name.trim() !== "" && email.trim() !== "");
  const isReady = $derived(
    selectedService !== null &&
      moment !== null &&
      !isTimeTaken &&
      !isInThePast &&
      areDetailsFilled,
  );

  /** Counts the busy slot requests, so an older response can't replace a newer one. */
  let busySlotsRequestNumber = 0;

  onMount(async () => {
    try {
      services = await listBookableServices();
    } catch (error) {
      servicesError = errorMessage(error);
    } finally {
      isLoadingServices = false;
    }
  });

  $effect(() => {
    loadBusySlots(selectedServiceId, date);
  });

  async function loadBusySlots(serviceId: number | null, day: string) {
    busySlotsRequestNumber += 1;
    const currentRequestNumber = busySlotsRequestNumber;
    busySlots = [];
    busySlotsError = null;
    if (serviceId === null || day === "") return;

    const { from, to } = dayBounds(day);

    try {
      const loadedBusySlots = await listBusySlots(serviceId, from, to);
      if (currentRequestNumber !== busySlotsRequestNumber) return;

      busySlots = loadedBusySlots;
    } catch {
      if (currentRequestNumber !== busySlotsRequestNumber) return;

      busySlotsError =
        "The times already taken couldn't be loaded. You can still send your request.";
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!isReady || selectedServiceId === null || moment === null) return;

    let customerPhoneNumber: string | null = phoneNumber.trim();
    if (customerPhoneNumber === "") {
      customerPhoneNumber = null;
    }

    const request: AppointmentRequest = {
      serviceId: selectedServiceId,
      dateOccurring: moment.toISOString(),
      customer: { name, email, phoneNumber: customerPhoneNumber },
    };
    isSending = true;
    bookingError = null;

    try {
      result = await requestAppointment(request);
      trackingPrefill.email = email;
    } catch (error) {
      bookingError = errorMessage(error);
      const isSlotConflict =
        error instanceof ApiRequestError &&
        error.conflict?.kind === ScheduleConflictKind.SlotTaken;
      if (isSlotConflict) {
        await loadBusySlots(selectedServiceId, date);
      }
    } finally {
      isSending = false;
    }
  }

  function track(appointmentNumber: string) {
    const query = new URLSearchParams({ number: appointmentNumber });

    router.navigate(Route.Tracking, `?${query}`);
  }

  /** Empties the time for another booking, keeping the customer's details. */
  function bookAnother() {
    result = null;
    time = "";
  }
</script>

<section class="BookingPage">
  <h1>Book an appointment</h1>

  {#if result && selectedService}
    <BookingConfirmation
      {result}
      serviceName={selectedService.name}
      onTrack={track}
      onBookAnother={bookAnother}
    />
  {:else if servicesError}
    <p class="message">{servicesError}</p>
  {:else if !isLoadingServices && services.length === 0}
    <p class="message">No services can be booked right now.</p>
  {:else}
    <form onsubmit={submit}>
      <fieldset>
        <legend>1. Choose a service</legend>
        <ServicePicker {services} bind:selectedServiceId />
      </fieldset>

      <fieldset disabled={selectedService === null}>
        <legend>2. Choose a day and a time</legend>
        <AppointmentTimePicker
          bind:date
          bind:time
          {busySlots}
          {busySlotsError}
          {isTimeTaken}
        />
        {#if isInThePast}
          <p class="error">This time has already passed.</p>
        {/if}
      </fieldset>

      <fieldset>
        <legend>3. Your contact details</legend>
        <CustomerDetailsFields bind:name bind:email bind:phoneNumber />
      </fieldset>

      {#if bookingError}
        <p class="error" role="alert">{bookingError}</p>
      {/if}

      <div class="actions">
        <Button variant="filled" disabled={!isReady || isSending}>
          Send my request
        </Button>
      </div>
    </form>
  {/if}
</section>

<style lang="scss">
  .BookingPage {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;

    h1 {
      @apply --m3-headline-medium;
      margin: 0;
    }
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 2rem;
  }

  fieldset {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    margin: 0;
    padding: 0;
    border: none;

    &:disabled {
      opacity: 0.5;
    }
  }

  legend {
    @apply --m3-title-medium;
    margin-bottom: 1rem;
    padding: 0;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
  }

  .message {
    color: var(--m3c-on-surface-variant);
  }

  .error {
    @apply --m3-body-medium;
    margin: 0;
    color: var(--m3c-error);
  }
</style>
