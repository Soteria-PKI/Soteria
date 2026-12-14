<script lang="ts">
  // Confirms Publish from services list and service page (SS-245).
  import { formatMoney } from "$lib/services";
  import Dialog from "./Dialog.svelte";

  let {
    serviceName,
    newPrice,
    currentPrice,
    busy = false,
    onconfirm,
    oncancel,
  }: {
    serviceName: string;
    newPrice: number;
    /** Null when service is not on the web yet (first publish). */
    currentPrice: number | null;
    busy?: boolean;
    onconfirm: () => void;
    oncancel: () => void;
  } = $props();
</script>

<Dialog
  title={`Publish ${serviceName}?`}
  confirmLabel="Publish"
  {busy}
  {onconfirm}
  {oncancel}
>
  <div class="publish-body">
    <p>
      The currently live version of this service will be replaced by the draft,
      and saved in version history.
    </p>

    <dl class="kv-rows kv-rows-boxed">
      <div class="kv-row-new">
        <dt>New price</dt>
        <dd>{formatMoney(newPrice)}</dd>
      </div>
      <div>
        <dt>Current price</dt>
        <dd>
          {currentPrice === null
            ? "not on the web yet"
            : formatMoney(currentPrice)}
        </dd>
      </div>
    </dl>

    <p class="kv-note">
      Appointments that are already booked keep the price they were booked with.
    </p>
  </div>
</Dialog>

<style>
  .publish-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }
  .publish-body p {
    margin: 0;
  }
</style>
