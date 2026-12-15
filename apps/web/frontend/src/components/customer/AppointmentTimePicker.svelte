<!--
  @component

  Picks the day and time of an appointment, listing the times already taken that day so the
  customer can avoid them. The second step of the
  [booking page](../../pages/customer/BookingPage.svelte), which loads the taken times.

  @example
  ```svelte
  <AppointmentTimePicker bind:date bind:time {busySlots} {busySlotsError} {isTimeTaken} />
  ```
-->

<script lang="ts">
  import { DateField, TextField } from "m3-svelte";
  import { todayDate } from "../../lib/booking/booking_time";
  import { formatTime } from "../../lib/format/date_format";
  import type { BusySlot } from "../../lib/types/BusySlot";

  interface Props {
    /** The picked day, as `YYYY-MM-DD`, or `""`. */
    date: string;
    /** The picked time, as `HH:MM`, or `""`. */
    time: string;
    /** The times already taken on the picked day. */
    busySlots: BusySlot[];
    /** Why the taken times couldn't be loaded, if they couldn't. */
    busySlotsError: string | null;
    /** Whether the picked time overlaps a taken one, which shows the time field in error. */
    isTimeTaken: boolean;
  }

  let {
    date = $bindable(),
    time = $bindable(),
    busySlots,
    busySlotsError,
    isTimeTaken,
  }: Props = $props();

  const minimumDate = todayDate();
</script>

<div class="AppointmentTimePicker">
  <div class="fields">
    <DateField label="Day" min={minimumDate} required bind:value={date} />
    <TextField
      label="Time"
      type="time"
      step={900}
      required
      error={isTimeTaken}
      bind:value={time}
    />
  </div>

  {#if isTimeTaken}
    <p class="error">This time is already taken. Please choose another one.</p>
  {/if}

  {#if busySlotsError}
    <p class="hint">{busySlotsError}</p>
  {:else if date !== "" && busySlots.length === 0}
    <p class="hint">Every time is still free on this day.</p>
  {:else if busySlots.length > 0}
    <div class="hint">
      Already taken on this day:
      <ul>
        {#each busySlots as busySlot (busySlot.startsAt)}
          <li>{formatTime(busySlot.startsAt)} – {formatTime(busySlot.endsAt)}</li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style lang="scss">
  .AppointmentTimePicker {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr));
    gap: 1rem;
  }

  .hint,
  .error {
    @apply --m3-body-medium;
    margin: 0;
  }

  .hint {
    color: var(--m3c-on-surface-variant);

    ul {
      display: flex;
      flex-wrap: wrap;
      gap: 0.25rem 1rem;
      margin: 0.25rem 0 0;
      padding-inline-start: 1.25rem;
    }
  }

  .error {
    color: var(--m3c-error);
  }
</style>
