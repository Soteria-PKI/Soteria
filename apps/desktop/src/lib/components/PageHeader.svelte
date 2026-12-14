<script lang="ts">
  // Top of a detail page (C5): back link, title with status, subtitle and
  // actions. With showTitle off (load error, not found) only back link shows.
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    backHref,
    backLabel,
    title = "",
    showTitle = true,
    subtitle,
    status,
    subtitleTrigger,
    actions,
  }: {
    backHref?: string;
    /** For example "Back to services". */
    backLabel?: string;
    title?: string;
    showTitle?: boolean;
    subtitle?: string;
    /** Status pill or Status text after title. */
    status?: Snippet;
    /** Control after subtitle, for example version history trigger. */
    subtitleTrigger?: Snippet;
    /** Buttons at right end. */
    actions?: Snippet;
  } = $props();
</script>

<header class="page-header">
  {#if backHref && backLabel}
    <a class="page-back" href={backHref}>
      <Icon name="arrow-left" size="sm" />
      {backLabel}
    </a>
  {/if}

  {#if showTitle}
    <div class="page-header-row">
      <div class="page-header-text">
        <div class="page-title-line">
          <h1 class="page-title">{title}</h1>
          {@render status?.()}
        </div>
        {#if subtitle || subtitleTrigger}
          <div class="page-subtitle-line">
            {#if subtitle}
              <p class="page-subtitle">{subtitle}</p>
            {/if}
            {@render subtitleTrigger?.()}
          </div>
        {/if}
      </div>

      {#if actions}
        <div class="page-actions">{@render actions()}</div>
      {/if}
    </div>
  {/if}
</header>

<style>
  .page-header {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .page-back {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    align-self: flex-start;
    font-size: var(--text-sm);
    font-weight: var(--font-weight-semibold);
    line-height: var(--line-height-normal);
    color: var(--accent-primary);
    text-decoration: none;
  }
  .page-back:hover {
    text-decoration: underline;
  }

  .page-header-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-12);
  }

  .page-header-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    flex: 1 1 auto;
    min-width: 0;
  }

  .page-title-line {
    display: flex;
    align-items: center;
    gap: var(--space-10);
  }

  .page-title {
    margin: 0;
    font-size: var(--text-xl);
    font-weight: var(--font-weight-bold);
    line-height: var(--line-height-normal);
    color: var(--text-title);
  }

  .page-subtitle-line {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .page-subtitle {
    margin: 0;
    font-size: var(--text-xs);
    line-height: var(--line-height-normal);
    color: var(--text-muted);
  }

  .page-actions {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }
</style>
