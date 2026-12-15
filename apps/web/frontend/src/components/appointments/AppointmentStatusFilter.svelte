<!--
  @component

  Chips to choose which appointments the [appointments page](../../pages/AppointmentsPage.svelte)
  lists: all of them, or only those with one status.

  @example
  ```svelte
  <AppointmentStatusFilter bind:status />
  ```
-->

<script lang="ts">
  import { Chip } from "m3-svelte";
  import { AppointmentStatus } from "../../lib/enums/AppointmentStatus";
  import { appointmentStatusLabel } from "../../lib/format/labels";

  interface Props {
    /** The chosen status, or `null` for every appointment. */
    status: `${AppointmentStatus}` | null;
  }

  let { status = $bindable() }: Props = $props();

  const statuses = Object.values(AppointmentStatus);
</script>

<div class="AppointmentStatusFilter" role="group" aria-label="Filter by status">
  {#each statuses as option (option)}
    <Chip
      variant="general"
      selected={status === option}
      onclick={() => (status = option)}
    >
      {appointmentStatusLabel(option)}
    </Chip>
  {/each}
  <Chip
    variant="general"
    selected={status === null}
    onclick={() => (status = null)}>All</Chip
  >
</div>

<style lang="scss">
  .AppointmentStatusFilter {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
</style>
