<!--
  @component

  Thanks the customer once their request is sent, with the number to track it. Replaces the form on
  the [booking page](../../pages/customer/BookingPage.svelte).

  @example
  ```svelte
  <BookingConfirmation {result} {serviceName} onTrack={track} onBookAnother={reset} />
  ```
-->

<script lang="ts">
  import { Button, Card, snackbar } from "m3-svelte";
  import { formatDateTime } from "../../lib/format/date_format";
  import type { AppointmentRequestResult } from "../../lib/types/AppointmentRequestResult";

  interface Props {
    result: AppointmentRequestResult;
    serviceName: string;
    /** Called to open the tracking page for this appointment. */
    onTrack: (appointmentNumber: string) => void;
    /** Called to empty the form for another booking. */
    onBookAnother: () => void;
  }

  const { result, serviceName, onTrack, onBookAnother }: Props = $props();

  async function copyNumber() {
    try {
      await navigator.clipboard.writeText(result.appointmentNumber);
      snackbar("Number copied.");
    } catch {
      snackbar("The number couldn't be copied.", undefined, true);
    }
  }
</script>

<Card variant="filled">
  <section class="BookingConfirmation">
    <h2>Request sent</h2>
    <p>
      We received your request for <strong>{serviceName}</strong> on
      <strong>{formatDateTime(result.dateOccurring)}</strong>. Our team will review it and contact
      you to confirm.
    </p>

    <div class="number">
      <span>Your appointment number</span>
      <strong>{result.appointmentNumber}</strong>
      <Button variant="text" onclick={copyNumber}>Copy</Button>
    </div>
    <p class="hint">
      Keep it: with the email you gave, it lets you follow your request or cancel it.
    </p>

    <div class="actions">
      <Button variant="text" onclick={onBookAnother}>Book another</Button>
      <Button variant="filled" onclick={() => onTrack(result.appointmentNumber)}
        >Track this request</Button
      >
    </div>
  </section>
</Card>

<style lang="scss">
  .BookingConfirmation {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;

    h2 {
      @apply --m3-headline-small;
      margin: 0;
    }

    p {
      @apply --m3-body-large;
      margin: 0;
    }

    .hint {
      @apply --m3-body-medium;
      color: var(--m3c-on-surface-variant);
    }

    .actions {
      display: flex;
      flex-wrap: wrap;
      justify-content: flex-end;
      gap: 0.5rem;
    }
  }

  .number {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1rem;

    span {
      @apply --m3-label-large;
      color: var(--m3c-on-surface-variant);
    }

    strong {
      @apply --m3-title-large;
      letter-spacing: 0.05em;
    }
  }
</style>
