<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { goto } from "$app/navigation";
  import PublishDialog from "$lib/components/PublishDialog.svelte";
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

  const countFor = (filter: Filter) =>
    services.filter((s) => inFilter(serviceState(s), filter)).length;

  const categoryName = (id: number | null) =>
    categories.find((c) => c.id === id)?.name ?? "—";

  const price = (s: CompleteService) =>
    finalPrice(s.service.price, s.calculatedPrice);

  const visible = $derived(
    services.filter((s) => {
      if (!inFilter(serviceState(s), activeFilter)) return false;
      const q = search.trim().toLowerCase();
      return (
        !q ||
        s.service.name.toLowerCase().includes(q) ||
        categoryName(s.service.categoryId).toLowerCase().includes(q)
      );
    }),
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
  <header class="services-header">
    <h1>Services</h1>
    <p>Packages of labour and items that customers can book on the web.</p>
  </header>

  <div class="services-card data-table-container">
    <div class="table-toolbar services-toolbar">
      <div class="search-input-wrapper">
        <input
          class="table-search-input"
          type="search"
          placeholder="Search services…"
          bind:value={search}
        />
      </div>

      <div class="status-filter-bar">
        {#each filters as f (f.value)}
          <button
            type="button"
            class="filter-btn"
            class:active={activeFilter === f.value}
            onclick={() => (activeFilter = f.value)}
          >
            {f.label}
            <span class="filter-count">{countFor(f.value)}</span>
          </button>
        {/each}
      </div>

      <button
        type="button"
        class="btn-primary-action services-new"
        onclick={() => goto("/services/new")}
      >
        New service
      </button>
    </div>

    {#if error && services.length > 0}
      <p class="services-error" role="alert">{error}</p>
    {/if}

    <div class="table-scroll-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-name">Service</th>
            <th class="col-category">Category</th>
            <th class="col-duration">Duration</th>
            <th class="col-price">Price</th>
            <th class="col-version">Version</th>
            <th class="col-status">Status</th>
            <th class="col-action"></th>
          </tr>
        </thead>

        <tbody>
          {#each visible as s (s.service.id)}
            {@const state = serviceState(s)}
            <tr
              class="service-row"
              class:archived={state === "archived"}
              onclick={() => open(s)}
            >
              <td><span class="cell-primary-text">{s.service.name}</span></td>
              <td>{categoryName(s.service.categoryId)}</td>
              <td>{formatDuration(s.duration)}</td>
              <td>{formatMoney(price(s))}</td>
              <td>{s.currentVersion === null ? "—" : `v${s.currentVersion}`}</td
              >
              <td>
                {#if state === "unpublished"}
                  <span class="services-changes">Unpublished changes</span>
                {:else if state === "draft"}
                  <span class="status-pill status-pill-neutral">Draft</span>
                {:else if state === "archived"}
                  <span class="status-pill status-pill-dark">Archived</span>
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
            <tr>
              <td colspan="7" class="cell-sub-text">
                {loading ? "Loading…" : (error ?? "No services.")}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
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
  .services-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    background: var(--bg-page, #eef2f6);
    font-family: var(--font-sans, "DM Sans", sans-serif);
  }

  .services-header h1 {
    margin: 0;
    font-size: var(--text-xl, 22px);
    color: var(--text-title, #0f172a);
  }
  .services-header p {
    margin: 4px 0 0;
    font-size: var(--text-sm, 13px);
    color: var(--text-muted, #64748b);
  }

  .services-toolbar {
    flex-wrap: wrap;
  }
  .services-toolbar :global(.search-input-wrapper) {
    flex: 0 1 260px;
    min-width: 0;
  }
  .services-new {
    margin-left: auto;
  }

  .services-error {
    margin: 0;
    padding: 8px 16px;
    font-size: var(--text-sm, 13px);
    color: var(--status-critical, #dc2626);
  }

  .services-card :global(.data-table) {
    table-layout: fixed;
  }
  .services-card :global(.data-table td) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .col-name {
    width: 26%;
  }
  .col-category {
    width: 14%;
  }
  .col-duration,
  .col-price {
    width: 11%;
  }
  .col-version {
    width: 9%;
  }
  .col-status {
    width: 17%;
  }
  .col-action {
    width: 12%;
    text-align: right;
  }

  .service-row {
    cursor: pointer;
  }
  .service-row.archived td {
    opacity: 0.55;
  }

  .services-changes {
    font-size: 12px;
    font-weight: 500;
    color: var(--status-awaiting, #d97706);
  }
</style>
