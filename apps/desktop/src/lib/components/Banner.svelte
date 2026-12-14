<script module lang="ts">
  export type BannerTone = "error" | "success" | "info";
</script>

<script lang="ts">
  // Message strip for page, load and save errors, done messages and notices
  // (S4, D20). Message text comes from caller as children.
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let {
    tone,
    actionLabel,
    onaction,
    ondismiss,
    children,
  }: {
    tone: BannerTone;
    /** Button at right end, for example "Dismiss". Needs onaction. */
    actionLabel?: string;
    onaction?: () => void;
    /** Shows a close icon button. */
    ondismiss?: () => void;
    children: Snippet;
  } = $props();

  const icons: Record<BannerTone, IconName> = {
    error: "alert",
    success: "check-circle",
    info: "info",
  };
</script>

<div
  class={["banner", `banner-${tone}`]}
  role={tone === "error" ? "alert" : "status"}
>
  <span class="banner-icon"><Icon name={icons[tone]} /></span>
  <div class="banner-text">{@render children()}</div>
  {#if actionLabel && onaction}
    <button type="button" class="btn btn-secondary btn-sm" onclick={onaction}
      >{actionLabel}</button
    >
  {/if}
  {#if ondismiss}
    <button
      type="button"
      class="banner-dismiss"
      aria-label="Dismiss"
      onclick={ondismiss}
    >
      <Icon name="close" size="xs" />
    </button>
  {/if}
</div>

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    padding: var(--space-10) var(--space-12);
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
    font-weight: var(--font-weight-regular);
    line-height: var(--line-height-normal);
  }

  .banner-error {
    background: var(--status-critical-bg);
    color: var(--status-critical-strong);
  }
  .banner-success {
    background: var(--status-completed-bg);
    color: var(--status-completed-strong);
  }
  .banner-info {
    background: var(--surface-muted);
    color: var(--text-body);
  }
  .banner-info .banner-icon {
    color: var(--text-muted);
  }

  .banner-icon {
    display: flex;
  }

  .banner-text {
    flex: 1 1 auto;
    min-width: 0;
  }
  /* Caller's paragraphs keep strip height to one padding. */
  .banner-text > :global(p) {
    margin: 0;
  }

  .banner-dismiss {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-2) var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: inherit;
    cursor: pointer;
    transition: background-color var(--duration-fast) var(--ease-default);
  }
  .banner-dismiss:hover {
    background: var(--overlay-neutral);
  }
</style>
