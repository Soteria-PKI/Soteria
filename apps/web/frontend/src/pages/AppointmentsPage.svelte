<!--
  @component

  Lists the appointment requests sent from the desktop app or the booking page, so staff can
  approve or reject them. Shown by `StaffPortal` for [`Route.Appointments`](../lib/router/Route.ts).
-->

<script lang="ts">
  import { snackbar } from "m3-svelte";
  import {
    approveAppointment,
    listAppointments,
    rejectAppointment,
  } from "../lib/api/appointments_api";
  import { AppointmentStatus } from "../lib/enums/AppointmentStatus";
  import { errorMessage } from "../lib/format/error_message";
  import AppointmentCard from "../components/appointments/AppointmentCard.svelte";
  import AppointmentStatusFilter from "../components/appointments/AppointmentStatusFilter.svelte";
  import RejectAppointmentDialog from "../components/appointments/RejectAppointmentDialog.svelte";
  import type { Appointment } from "../lib/types/Appointment";

  let appointments = $state<Appointment[]>([]);
  let appointmentsError = $state<string | null>(null);
  let busyAppointmentId = $state<number | null>(null);
  let rejectedAppointment = $state<Appointment | null>(null);
  let status = $state<`${AppointmentStatus}` | null>(AppointmentStatus.Pending);
  let isLoading = $state(true);
  let isRejectDialogOpen = $state(false);

  /** Counts the list requests, so an older response can't replace a newer one. */
  let requestNumber = 0;

  $effect(() => {
    load(status);
  });

  async function load(filterStatus: `${AppointmentStatus}` | null) {
    requestNumber += 1;
    const currentRequestNumber = requestNumber;
    isLoading = true;

    try {
      const loadedAppointments = await listAppointments(filterStatus);
      if (currentRequestNumber !== requestNumber) return;

      appointments = loadedAppointments;
      appointmentsError = null;
    } catch (error) {
      if (currentRequestNumber !== requestNumber) return;

      appointmentsError = errorMessage(error);
    } finally {
      if (currentRequestNumber === requestNumber) {
        isLoading = false;
      }
    }
  }

  async function approve(appointment: Appointment) {
    busyAppointmentId = appointment.id;

    try {
      await approveAppointment(appointment.id);
      snackbar(`${appointment.appointmentNumber} approved.`);
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
    } finally {
      busyAppointmentId = null;
      await load(status);
    }
  }

  function openRejection(appointment: Appointment) {
    rejectedAppointment = appointment;
    isRejectDialogOpen = true;
  }

  async function reject(appointment: Appointment, reason: string) {
    busyAppointmentId = appointment.id;

    try {
      await rejectAppointment(appointment.id, { reason });
      snackbar(`${appointment.appointmentNumber} rejected.`);
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
    } finally {
      busyAppointmentId = null;
      await load(status);
    }
  }
</script>

<section class="AppointmentsPage">
  <header>
    <h1>Appointments</h1>
    <AppointmentStatusFilter bind:status />
  </header>

  {#if appointmentsError}
    <p class="message">{appointmentsError}</p>
  {:else if !isLoading && appointments.length === 0}
    <p class="message">No appointments here.</p>
  {/if}

  <ul aria-busy={isLoading}>
    {#each appointments as appointment (appointment.id)}
      <li>
        <AppointmentCard
          {appointment}
          isBusy={busyAppointmentId === appointment.id}
          onApprove={approve}
          onReject={openRejection}
        />
      </li>
    {/each}
  </ul>
</section>

<RejectAppointmentDialog
  bind:open={isRejectDialogOpen}
  appointment={rejectedAppointment}
  onConfirm={reject}
/>

<style lang="scss">
  .AppointmentsPage {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;

    header {
      display: flex;
      flex-direction: column;
      gap: 1rem;
    }

    h1 {
      @apply --m3-headline-medium;
      margin: 0;
    }

    ul {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(22rem, 1fr));
      gap: 1rem;
      margin: 0;
      padding: 0;
      list-style: none;
    }
  }

  .message {
    color: var(--m3c-on-surface-variant);
  }
</style>
