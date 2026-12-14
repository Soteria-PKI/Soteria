<script lang="ts">
  // Version subtitle of a service as a trigger (G9, Q4): opens list of
  // versions, newest first, with Restore on each row that is not current.
  import { invoke } from "@tauri-apps/api/core";
  import type { ServiceVersion } from "$lib/types/ServiceVersion";
  import Icon from "./Icon.svelte";

  let {
    serviceId,
    subtitle,
    workingCopy,
    restoredFrom = null,
    restoreBlocked,
    onrestore,
    onerror,
  }: {
    serviceId: number;
    /** Version subtitle, for example "v1 published 2026-08-15". */
    subtitle: string;
    /** Shows "Working copy" row: service is a draft or has changes. */
    workingCopy: boolean;
    /** Version just restored into working copy. */
    restoredFrom?: number | null;
    /** Why Restore is off now, for example unsaved changes. */
    restoreBlocked?: string;
    onrestore: (versionNumber: number) => Promise<void>;
    onerror: (message: string) => void;
  } = $props();

  const panelId = `versions-${Math.random().toString(36).slice(2)}`;
  let root: HTMLElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  let open = $state(false);
  let versions = $state<ServiceVersion[]>([]);
  let restoring = $state(false);

  async function toggle() {
    if (open) {
      open = false;
      return;
    }
    try {
      versions = await invoke<ServiceVersion[]>("read_service_versions", {
        id: serviceId,
      });
      open = true;
    } catch (e) {
      onerror(e instanceof Error ? e.message : String(e));
    }
  }

  async function restore(versionNumber: number) {
    restoring = true;
    try {
      await onrestore(versionNumber);
    } finally {
      restoring = false;
    }
  }

  // Current row: working copy when it shows, else newest version.
  const isCurrent = (v: ServiceVersion) => !workingCopy && v.isNewest;
</script>

<svelte:window
  onclick={(e) => {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }}
  onkeydown={(e) => {
    if (open && e.key === "Escape") {
      open = false;
      trigger?.focus();
    }
  }}
/>

<span class="version-history" bind:this={root}>
  <button
    bind:this={trigger}
    type="button"
    class="version-trigger"
    aria-haspopup="true"
    aria-expanded={open}
    aria-controls={panelId}
    onclick={toggle}
  >
    <span class="version-trigger-text">{subtitle}</span>
    <Icon name="chevron-down" size="sm" />
  </button>

  {#if open}
    <div id={panelId} class="version-panel" role="region" aria-label="Versions">
      <p class="version-group">Versions</p>
      <ul class="version-list">
        {#if workingCopy}
          <li class="version-row version-row-current">
            <span class="version-info">
              <span class="version-name">Working copy</span>
              {#if restoredFrom !== null}
                <span class="version-detail">Restored from v{restoredFrom}</span
                >
              {/if}
            </span>
            <span class="status-pill status-pill-neutral">Draft</span>
            <span class="version-end status-text status-text-completed"
              >Current</span
            >
          </li>
        {/if}
        {#each versions as v (v.id)}
          <li class={["version-row", { "version-row-current": isCurrent(v) }]}>
            <span class="version-info">
              <span class="version-name">v{v.versionNumber}</span>
              {#if v.publishedOn}
                <span class="version-detail">{v.publishedOn}</span>
              {/if}
            </span>
            <span class="status-pill status-pill-completed">Published</span>
            {#if isCurrent(v)}
              <span class="version-end status-text status-text-completed"
                >Current</span
              >
            {:else}
              <button
                type="button"
                class="version-end version-restore"
                disabled={restoring || !!restoreBlocked}
                title={restoreBlocked}
                aria-label="Restore v{v.versionNumber}"
                onclick={() => restore(v.versionNumber)}>Restore</button
              >
            {/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</span>

<style>
  .version-history {
    position: relative;
    display: inline-flex;
  }

  /* Looks like page subtitle; hover underlines text only, as a Link */
  .version-trigger {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    border: none;
    border-radius: var(--radius-md);
    background: none;
    font-family: var(--font-sans);
    font-size: var(--text-xs);
    line-height: var(--line-height-normal);
    color: var(--text-muted);
    cursor: pointer;
  }
  .version-trigger:hover .version-trigger-text {
    text-decoration: underline;
  }

  /* Panel as Option list */
  .version-panel {
    position: absolute;
    z-index: var(--z-dropdown);
    top: calc(100% + var(--space-4));
    left: 0;
    box-sizing: border-box;
    width: var(--layout-popover-width);
    max-height: var(--layout-dropdown-max-height);
    overflow-y: auto;
    padding: var(--space-4);
    background: var(--surface-main);
    border: var(--border-width) solid var(--border-color);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-lg);
  }

  .version-group {
    margin: 0;
    padding: var(--space-6) var(--space-10) var(--space-2);
    font-size: var(--text-3xs);
    font-weight: var(--font-weight-semibold);
    line-height: var(--line-height-normal);
    letter-spacing: var(--letter-spacing-caps);
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .version-list {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .version-row {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    padding: var(--space-6) var(--space-10);
  }
  /* Divider between rows */
  .version-row + .version-row {
    border-top: var(--border-width) solid var(--border-color);
  }
  .version-row-current {
    background: var(--accent-subtle);
  }

  .version-info {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    flex: 1 1 auto;
    min-width: 0;
  }
  .version-name {
    font-size: var(--text-sm);
    font-weight: var(--font-weight-semibold);
    line-height: var(--line-height-normal);
    color: var(--text-title);
  }
  .version-detail {
    font-size: var(--text-xs);
    line-height: var(--line-height-normal);
    color: var(--text-muted);
  }

  .version-end {
    flex-shrink: 0;
  }

  /* Link inline (N3) */
  .version-restore {
    margin: 0;
    padding: 0;
    border: none;
    background: none;
    font-family: var(--font-sans);
    font-size: var(--text-sm);
    font-weight: var(--font-weight-semibold);
    line-height: var(--line-height-normal);
    color: var(--accent-primary);
    cursor: pointer;
  }
  .version-restore:hover {
    text-decoration: underline;
  }
  .version-restore:disabled {
    opacity: var(--opacity-disabled);
    text-decoration: none;
    cursor: not-allowed;
  }
</style>
