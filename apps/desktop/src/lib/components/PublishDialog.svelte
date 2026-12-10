<script lang="ts">
  // Confirms Publish from services list and service page (SS-245).
  import { formatMoney } from "$lib/services";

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

  let confirmButton: HTMLButtonElement | undefined = $state();
  $effect(() => confirmButton?.focus());
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && !busy) oncancel();
  }}
/>

<div class="publish-scrim">
  <div
    class="publish-dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="publish-title"
  >
    <h2 id="publish-title">Publish {serviceName}?</h2>
    <p>
      The currently live version of this service will be replaced by the draft,
      and saved in version history.
    </p>

    <dl class="publish-prices">
      <div>
        <dt>New price</dt>
        <dd class="publish-new">{formatMoney(newPrice)}</dd>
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

    <p class="publish-note">
      Appointments that are already booked keep the price they were booked with.
    </p>

    <div class="publish-actions">
      <button
        type="button"
        class="btn btn-secondary"
        disabled={busy}
        onclick={oncancel}>Cancel</button
      >
      <button
        type="button"
        class="btn btn-primary"
        disabled={busy}
        bind:this={confirmButton}
        onclick={onconfirm}>Publish</button
      >
    </div>
  </div>
</div>

<style>
  .publish-scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(15, 23, 42, 0.4);
  }

  .publish-dialog {
    width: min(440px, calc(100vw - 32px));
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 24px;
    background: var(--surface-main, #ffffff);
    border: 1px solid var(--border-color, #e2e8f0);
    border-radius: var(--radius-lg, 6px);
    box-shadow: var(--shadow-lg);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }

  h2 {
    margin: 0;
    font-size: var(--text-lg, 18px);
    color: var(--text-title, #0f172a);
  }

  p {
    margin: 0;
    font-size: var(--text-sm, 13px);
    color: var(--text-body, #334155);
  }

  .publish-prices {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    background: var(--surface-sidebar, #f8fafc);
    border: 1px solid var(--border-color, #e2e8f0);
    border-radius: var(--radius-md, 4px);
    font-size: var(--text-sm, 13px);
  }

  .publish-prices div {
    display: flex;
    justify-content: space-between;
  }

  .publish-prices dt {
    color: var(--text-body, #334155);
  }

  .publish-prices dd {
    margin: 0;
    font-weight: 600;
    color: var(--text-title, #0f172a);
  }

  .publish-prices .publish-new {
    font-weight: 700;
    color: var(--status-awaiting, #d97706);
  }

  .publish-note {
    font-size: var(--text-xs, 12px);
    color: var(--text-muted, #64748b);
  }

  .publish-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
