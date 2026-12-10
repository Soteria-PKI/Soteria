<script lang="ts">
  // Confirms deletion of a draft that was never published (SS-245).
  let {
    serviceName,
    busy = false,
    onconfirm,
    oncancel,
  }: {
    serviceName: string;
    busy?: boolean;
    onconfirm: () => void;
    oncancel: () => void;
  } = $props();

  // Cancel has focus: a stray Enter does not delete.
  let cancelButton: HTMLButtonElement | undefined = $state();
  $effect(() => cancelButton?.focus());
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && !busy) oncancel();
  }}
/>

<div class="delete-scrim">
  <div
    class="delete-dialog"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="delete-title"
    aria-describedby="delete-body"
  >
    <h2 id="delete-title">Delete {serviceName}?</h2>
    <p id="delete-body">
      This draft was never published, it can be safely deleted. You cannot undo
      this.
    </p>
    <div class="delete-actions">
      <button
        type="button"
        class="btn btn-secondary"
        disabled={busy}
        bind:this={cancelButton}
        onclick={oncancel}>Cancel</button
      >
      <button
        type="button"
        class="btn btn-danger"
        disabled={busy}
        onclick={onconfirm}>Delete</button
      >
    </div>
  </div>
</div>

<style>
  .delete-scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(15, 23, 42, 0.4);
  }

  .delete-dialog {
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

  .delete-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
