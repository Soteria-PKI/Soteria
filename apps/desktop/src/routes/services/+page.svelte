<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { goto } from "$app/navigation";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import PublishDialog from "$lib/components/PublishDialog.svelte";
  import { fuzzyFilter } from "$lib/fuzzy";
  import {
    finalPrice,
    formatDuration,
    formatMoney,
    serviceState,
    type ServiceState,
  } from "$lib/services";
  import type { Category } from "$lib/types/Category";
  import type { CompleteService } from "$lib/types/CompleteService";

  type Filter = "all" | "draft" | "published" | "archived";

  let services = $state<CompleteService[]>([]);
  let categories = $state<Category[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let search = $state("");
  let activeFilter = $state<Filter>("all");
  let publishing = $state<CompleteService | null>(null);
  let busy = $state(false);

  async function load() {
    try {
      [services, categories] = await Promise.all([
        invoke<CompleteService[]>("read_complete_service"),
        invoke<Category[]>("read_category"),
      ]);
      error = null;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  onMount(load);

  const filters: { label: string; value: Filter }[] = [
    { label: "All", value: "all" },
    { label: "Draft", value: "draft" },
    { label: "Published", value: "published" },
    { label: "Archived", value: "archived" },
  ];

  // "All" hides archived services; "Published" includes unpublished changes.
  const inFilter = (state: ServiceState, filter: Filter) =>
    filter === "all"
      ? state !== "archived"
      : filter === "published"
        ? state === "published" || state === "unpublished"
        : state === filter;

  const categoryName = (id: number | null) =>
    categories.find((c) => c.id === id)?.name ?? "—";

  const price = (s: CompleteService) =>
    finalPrice(s.service.price, s.calculatedPrice);

  // Services that match search, with their status cell state. Tab counts
  // come from these rows, so they show matches while a search is active.
  const matches = $derived(
    fuzzyFilter(services, search, (s) => [
      s.service.name,
      categoryName(s.service.categoryId),
    ]).map((s) => ({ s, state: serviceState(s) })),
  );

  const countFor = (filter: Filter) =>
    matches.filter(({ state }) => inFilter(state, filter)).length;

  const visible = $derived(
    matches.filter(({ state }) => inFilter(state, activeFilter)),
  );

  async function confirmPublish() {
    if (!publishing) return;
    busy = true;
    try {
      await invoke("publish_service", { id: publishing.service.id });
      publishing = null;
      await load();
    } catch (e) {
      error = String(e);
      publishing = null;
    } finally {
      busy = false;
    }
  }

  async function restore(s: CompleteService) {
    try {
      await invoke("restore_service", { id: s.service.id });
      await load();
    } catch (e) {
      error = String(e);
    }
  }

  const open = (s: CompleteService) => goto(`/services/${s.service.id}`);
</script>

<section class="services-screen">
  <h1 class="visually-hidden">Services</h1>

  <div class="page-toolbar">
    <div class="search-input-wrapper">
      <span class="table-search-icon"><Icon name="search" size="sm" /></span>
      <input
        class="table-search-input"
        type="search"
        placeholder="Search services…"
        aria-label="Search services"
        bind:value={search}
      />
    </div>

    <div class="status-filter-bar">
      {#each filters as f (f.value)}
        <button
          type="button"
          class={["filter-btn", { active: activeFilter === f.value }]}
          aria-pressed={activeFilter === f.value}
          onclick={() => (activeFilter = f.value)}
        >
          {f.label}
          <span
            class={[
              "count-chip",
              { "count-chip-accent": activeFilter === f.value },
            ]}>{countFor(f.value)}</span
          >
        </button>
      {/each}
    </div>

    <button
      type="button"
      class="btn btn-primary"
      onclick={() => goto("/services/new")}
    >
      New service
    </button>
  </div>

  <div class="services-content">
    {#if error && services.length > 0}
      <Banner tone="error" ondismiss={() => (error = null)}>
        <p>{error}</p>
      </Banner>
    {/if}

    <div class="services-table data-table-container">
      <div class="table-scroll-wrap">
        <table class="data-table">
          <thead>
            <tr>
              <th>Service</th>
              <th class="col-md">Category</th>
              <th class="col-narrow">Duration</th>
              <th class="col-money cell-money">Price</th>
              <th class="col-narrow">Version</th>
              <th class="col-md">Status</th>
              <th class="col-action"
                ><span class="visually-hidden">Action</span></th
              >
            </tr>
          </thead>

          <tbody>
            {#each visible as { s, state } (s.service.id)}
              <tr
                class={["service-row", { "row-muted": state === "archived" }]}
                onclick={() => open(s)}
              >
                <td><span class="cell-primary-text">{s.service.name}</span></td>
                <td>{categoryName(s.service.categoryId)}</td>
                <td>{formatDuration(s.duration)}</td>
                <td class="cell-money">{formatMoney(price(s))}</td>
                <td
                  >{s.currentVersion === null
                    ? "—"
                    : `v${s.currentVersion}`}</td
                >
                <td>
                  {#if state === "unpublished"}
                    <span class="status-text status-text-awaiting"
                      >Unpublished changes</span
                    >
                  {:else if state === "draft"}
                    <span class="status-pill status-pill-neutral">Draft</span>
                  {:else if state === "archived"}
                    <span class="status-pill status-pill-archived"
                      >Archived</span
                    >
                  {:else}
                    <span class="status-pill status-pill-completed"
                      >Published</span
                    >
                  {/if}
                </td>
                <td class="col-action">
                  {#if state === "draft" || state === "unpublished"}
                    <button
                      type="button"
                      class="btn btn-primary btn-sm"
                      onclick={(e) => {
                        e.stopPropagation();
                        publishing = s;
                      }}>Publish</button
                    >
                  {:else if state === "archived"}
                    <button
                      type="button"
                      class="btn btn-secondary btn-sm"
                      onclick={(e) => {
                        e.stopPropagation();
                        restore(s);
                      }}>Restore</button
                    >
                  {:else}
                    <button
                      type="button"
                      class="btn btn-secondary btn-sm"
                      onclick={(e) => {
                        e.stopPropagation();
                        open(s);
                      }}>Edit</button
                    >
                  {/if}
                </td>
              </tr>
            {:else}
              <tr class="state-row">
                <td colspan="7">
                  {#if !loading && error}
                    <Banner tone="error"><p>{error}</p></Banner>
                  {:else}
                    <p class="empty-state">
                      {loading ? "Loading…" : "No services."}
                    </p>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  </div>
</section>

{#if publishing}
  <PublishDialog
    serviceName={publishing.service.name}
    newPrice={price(publishing)}
    currentPrice={publishing.currentPrice}
    {busy}
    onconfirm={confirmPublish}
    oncancel={() => (publishing = null)}
  />
{/if}

<style>
  /* List page preset: page-top toolbar, then full-width table */
  .services-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    background: var(--bg-page);
  }

  .services-content {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    padding: var(--layout-page-gutter);
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    border: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  .services-table :global(.data-table) {
    table-layout: fixed;
  }
  .services-table :global(.data-table td) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .col-narrow {
    width: var(--table-col-narrow-width);
  }
  .col-money {
    width: var(--table-col-money-width);
  }
  .col-md {
    width: var(--table-col-md-width);
  }
  /* Fits "Publish" and "Restore" sm buttons */
  .col-action {
    width: var(--table-col-money-width);
    text-align: right;
  }

  .service-row {
    cursor: pointer;
  }

  /* Empty state or load error alone in rows (G14) */
  .services-table .state-row:hover {
    background: none;
  }
  .services-table .state-row td {
    padding: var(--space-12);
    white-space: normal;
  }
</style>
