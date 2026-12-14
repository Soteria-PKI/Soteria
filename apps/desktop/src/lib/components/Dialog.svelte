<script module lang="ts">
  export type DialogTone = "normal" | "danger";
</script>

<script lang="ts">
  // Modal dialog with Cancel and one confirm button (C21). tone "danger" for
  // actions that hide or delete data, "normal" for others (publish).
  // Optional third action (G23) is a secondary button between Cancel and
  // confirm, for example "Add anyway". Body comes from caller as children.
  import { onMount, type Snippet } from "svelte";

  let {
    title,
    tone = "normal",
    confirmLabel,
    confirmDisabled = false,
    secondaryLabel,
    onsecondary,
    busy = false,
    onconfirm,
    oncancel,
    children,
  }: {
    title: string;
    tone?: DialogTone;
    confirmLabel: string;
    confirmDisabled?: boolean;
    /** Third action; shown only with onsecondary. */
    secondaryLabel?: string;
    onsecondary?: () => void;
    /** Disables all buttons and Escape while an action runs. */
    busy?: boolean;
    onconfirm: () => void;
    oncancel: () => void;
    children?: Snippet;
  } = $props();

  const id = `dialog-${Math.random().toString(36).slice(2)}`;
  let cancelButton: HTMLButtonElement | undefined = $state();
  let confirmButton: HTMLButtonElement | undefined = $state();

  // Danger: Cancel has focus, so a stray Enter does not confirm. On close,
  // focus goes back to element that opened dialog, if it is still on page.
  onMount(() => {
    const opener = document.activeElement;
    if (tone === "danger" || confirmDisabled) cancelButton?.focus();
    else confirmButton?.focus();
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

<div class="dialog-scrim">
  <div
    class="dialog"
    role={tone === "danger" ? "alertdialog" : "dialog"}
    aria-modal="true"
    aria-labelledby={`${id}-title`}
    aria-describedby={children ? `${id}-body` : undefined}
  >
    <h2 id={`${id}-title`} class="dialog-title">{title}</h2>
    {#if children}
      <div id={`${id}-body`} class="dialog-body">{@render children()}</div>
    {/if}
    <div class="dialog-actions">
      <button
        type="button"
        class="btn btn-secondary"
        disabled={busy}
        bind:this={cancelButton}
        onclick={oncancel}>Cancel</button
      >
      {#if secondaryLabel && onsecondary}
        <button
          type="button"
          class="btn btn-secondary"
          disabled={busy}
          onclick={onsecondary}>{secondaryLabel}</button
        >
      {/if}
      <button
        type="button"
        class={["btn", tone === "danger" ? "btn-danger" : "btn-primary"]}
        disabled={busy || confirmDisabled}
        bind:this={confirmButton}
        onclick={onconfirm}>{confirmLabel}</button
      >
    </div>
  </div>
</div>

<style>
  .dialog-scrim {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 var(--layout-page-gutter);
    background: var(--overlay-scrim);
  }

  .dialog {
    width: 100%;
    max-width: var(--layout-dialog-width);
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    padding: var(--space-24);
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-lg);
  }

  .dialog-title {
    margin: 0;
    font-size: var(--text-lg);
    font-weight: var(--font-weight-bold);
    line-height: var(--line-height-normal);
    color: var(--text-title);
  }

  .dialog-body {
    font-size: var(--text-sm);
    line-height: var(--line-height-normal);
    color: var(--text-body);
  }
  /* Body sits in a flex column with gap: browser margins of caller's top-level
     paragraphs would double that space. */
  .dialog-body > :global(p) {
    margin: 0;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-8);
  }
</style>
