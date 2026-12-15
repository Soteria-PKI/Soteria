<!--
  @component

  A colored label with an appointment's status, such as "Pending". Used by staff on each
  [`AppointmentCard`](./AppointmentCard.svelte), and by customers on the tracking page's
  [`RequestStatusCard`](../customer/RequestStatusCard.svelte).
-->

<script lang="ts">
  import { AppointmentStatus } from "../../lib/enums/AppointmentStatus";
  import { appointmentStatusLabel } from "../../lib/format/labels";

  interface Props {
    status: `${AppointmentStatus}`;
  }

  const { status }: Props = $props();
</script>

<span class="AppointmentStatusBadge {status}">{appointmentStatusLabel(status)}</span>

<style lang="scss">
  .AppointmentStatusBadge {
    @apply --m3-label-large;
    padding: 0.25rem 0.75rem;
    border-radius: var(--m3-shape-full);
    white-space: nowrap;

    &.pending {
      background-color: var(--m3c-tertiary-container);
      color: var(--m3c-on-tertiary-container);
    }

    &.approved {
      background-color: var(--m3c-primary-container-subtle);
      color: var(--m3c-on-primary-container-subtle);
    }

    &.rejected {
      background-color: var(--m3c-error-container-subtle);
      color: var(--m3c-on-error-container-subtle);
    }

    &.cancelled {
      background-color: var(--m3c-surface-container-highest);
      color: var(--m3c-on-surface-variant);
    }
  }
</style>
