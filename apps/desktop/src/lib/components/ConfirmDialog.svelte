<script lang="ts">
  // Asks to confirm an action that hides or deletes data (SS-245, SS-248).
  // Body comes from caller as children.
  import type { Snippet } from "svelte";

  let {
    title,
    confirmLabel,
    busy = false,
    onconfirm,
    oncancel,
    children,
  }: {
    title: string;
    confirmLabel: string;
    busy?: boolean;
    onconfirm: () => void;
    oncancel: () => void;
    children?: Snippet;
  } = $props();

  // Cancel has focus: a stray Enter does not confirm. On close, focus goes
  // back to element that opened dialog, if it is still on page.
  let cancelButton: HTMLButtonElement | undefined = $state();
  $effect(() => {
    const opener = document.activeElement;
    cancelButton?.focus();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && !busy) oncancel();
  }}
/>

<div class="confirm-scrim">
  <div
    class="confirm-dialog"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="confirm-title"
    aria-describedby={children ? "confirm-body" : undefined}
  >
    <h2 id="confirm-title">{title}</h2>
    {#if children}
      <div id="confirm-body" class="confirm-body">{@render children()}</div>
    {/if}
    <div class="confirm-actions">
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
        onclick={onconfirm}>{confirmLabel}</button
      >
    </div>
  </div>
</div>

<style>
  .confirm-scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(15, 23, 42, 0.4);
  }

  .confirm-dialog {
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

  .confirm-body {
    font-size: var(--text-sm, 13px);
    color: var(--text-body, #334155);
  }

  /* Body sits in a flex column with gap: browser margins of caller's top-level
     paragraphs would double that space. */
  .confirm-body > :global(p) {
    margin: 0;
  }

  .confirm-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
