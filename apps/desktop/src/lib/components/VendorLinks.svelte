<script lang="ts">
  // Vendors card of item and box edit screens (SS-259): vendor links with
  // vendor SKU, cost and one preferred link. Each action saves full list
  // with set_vendor_links at once, then reads links again.
  import { invoke } from "@tauri-apps/api/core";
  import { formatMoney } from "$lib/services";
  import type { JuncItemBoxVendor } from "$lib/types/JuncItemBoxVendor";
  import type { JuncItemVendor } from "$lib/types/JuncItemVendor";
  import type { Vendor } from "$lib/types/Vendor";
  import type { VendorLinkInput } from "$lib/types/VendorLinkInput";
  import type { VendorLinkOwner } from "$lib/types/VendorLinkOwner";
  import Banner from "./Banner.svelte";
  import Icon from "./Icon.svelte";
  import Select, { type SelectOption } from "./Select.svelte";

  let {
    kind,
    id,
    vendors,
  }: {
    /** Owner of links: an item or a box. */
    kind: "item" | "box";
    id: number;
    vendors: Vendor[];
  } = $props();

  type Link = {
    vendorId: number;
    cost: number | null;
    vendorSku: string | null;
    preferred: boolean;
  };

  let links = $state<Link[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let busy = $state(false);
  let saveError = $state<string | null>(null);

  let newVendor = $state<number | string | null>(null);
  let newSku = $state("");
  let newCost = $state<number | null>(null);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  const vendorName = (vendorId: number) =>
    vendors.find((v) => v.id === vendorId)?.name ?? `Vendor #${vendorId}`;

  /** Preferred link first, then by vendor name. */
  const sorted = (list: Link[]) =>
    [...list].sort(
      (a, b) =>
        Number(b.preferred) - Number(a.preferred) ||
        vendorName(a.vendorId).localeCompare(vendorName(b.vendorId)),
    );

  async function readLinks(): Promise<Link[]> {
    if (kind === "item") {
      const rows = await invoke<JuncItemVendor[]>("read_junc_item_vendor");
      return rows.filter((r) => r.itemId === id);
    }
    const rows = await invoke<JuncItemBoxVendor[]>("read_junc_item_box_vendor");
    return rows.filter((r) => r.itemBoxId === id);
  }

  async function load() {
    loadError = null;
    try {
      links = sorted(
        (await readLinks()).map((r) => ({
          vendorId: r.vendorId,
          cost: r.cost,
          vendorSku: r.vendorSku,
          preferred: r.preferred,
        })),
      );
    } catch (e) {
      loadError = message(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    load();
  });

  /** Saves `next` as all links of owner, then reads them again. */
  async function save(next: Link[]): Promise<boolean> {
    // Links read last may be old after a failed read: no save from them.
    if (busy || loadError) return false;
    busy = true;
    saveError = null;
    const owner: VendorLinkOwner =
      kind === "item" ? { item: id } : { itemBox: id };
    const input: VendorLinkInput[] = next.map((l) => ({
      vendorId: l.vendorId,
      cost: l.cost,
      vendorSku: l.vendorSku,
      preferred: l.preferred,
    }));
    let saved = true;
    try {
      await invoke("set_vendor_links", { owner, links: input });
    } catch (e) {
      saveError = message(e);
      saved = false;
    }
    await load();
    busy = false;
    return saved;
  }

  // An emptied number input gives undefined, so == null covers both.
  const costValid = (c: number | null | undefined) =>
    c != null && Number.isFinite(c) && c >= 0;

  const linked = $derived(new Set(links.map((l) => l.vendorId)));
  const vendorOptions = $derived<SelectOption[]>(
    vendors.map((v) => ({
      value: v.id,
      label: v.name,
      disabled: linked.has(v.id),
    })),
  );
  const canAdd = $derived(
    !busy &&
      !loadError &&
      newVendor !== null &&
      !linked.has(Number(newVendor)) &&
      costValid(newCost),
  );

  async function add() {
    if (!canAdd || newCost == null) return;
    const link: Link = {
      vendorId: Number(newVendor),
      cost: newCost,
      vendorSku: newSku.trim() === "" ? null : newSku.trim(),
      // First link becomes preferred link.
      preferred: links.length === 0,
    };
    if (await save([...links, link])) {
      newVendor = null;
      newSku = "";
      newCost = null;
    }
  }

  const setPreferred = (vendorId: number) =>
    save(links.map((l) => ({ ...l, preferred: l.vendorId === vendorId })));

  // Without preferred link, first remaining link becomes preferred.
  function remove(link: Link) {
    const rest = links.filter((l) => l.vendorId !== link.vendorId);
    save(
      link.preferred
        ? rest.map((l, index) => ({ ...l, preferred: index === 0 }))
        : rest,
    );
  }

  function addOnEnter(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      add();
    }
  }
</script>

<div class="contents-card">
  <h2 class="card-title">Vendors</h2>
  {#if loadError || saveError}
    <div class="vendor-banner">
      {#if loadError}
        <Banner tone="error" actionLabel="Reload" onaction={load}
          ><p>Could not read the vendors: {loadError}</p></Banner
        >
      {/if}
      {#if saveError}
        <Banner tone="error" ondismiss={() => (saveError = null)}
          ><p>{saveError}</p></Banner
        >
      {/if}
    </div>
  {/if}
  <table class="data-table contents-table">
    <thead>
      <tr>
        <th>Vendor</th>
        <th class="col-sku">Vendor SKU</th>
        <th class="col-money cell-money">Cost</th>
        <th class="col-preferred"></th>
        <th class="col-action"></th>
      </tr>
    </thead>
    <tbody>
      <tr class="add-row">
        <td>
          <Select
            options={vendorOptions}
            bind:value={newVendor}
            placeholder="Add a vendor…"
            ariaLabel="Vendor to add"
            disabled={busy || !!loadError}
          />
        </td>
        <td class="col-sku">
          <input
            class="form-input text-input-sm"
            placeholder="Optional"
            aria-label="Vendor SKU to add"
            disabled={busy || !!loadError}
            bind:value={newSku}
            onkeydown={addOnEnter}
          />
        </td>
        <td class="col-money">
          <div class="money-field">
            <span class="money-prefix">$</span>
            <input
              class="form-input cost-input-sm"
              type="number"
              min="0"
              step="0.01"
              placeholder="0.00"
              aria-label="Cost to add"
              aria-invalid={newCost != null && !costValid(newCost)}
              disabled={busy || !!loadError}
              bind:value={newCost}
              onkeydown={addOnEnter}
            />
          </div>
        </td>
        <td></td>
        <td class="col-action">
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            disabled={!canAdd}
            onclick={add}>Add</button
          >
        </td>
      </tr>
      {#if loading}
        <tr class="state-row">
          <td colspan="5"><p class="empty-state">Loading…</p></td>
        </tr>
      {:else}
        {#each links as link (link.vendorId)}
          <tr>
            <td
              ><span class="cell-primary-text">{vendorName(link.vendorId)}</span
              ></td
            >
            <td class="col-sku cell-sub-text">{link.vendorSku ?? "—"}</td>
            <td class="col-money cell-money">
              {link.cost === null ? "—" : formatMoney(link.cost)}
            </td>
            <td class="col-preferred">
              {#if link.preferred}
                <span class="status-pill status-pill-completed">Preferred</span>
              {:else}
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  disabled={busy || !!loadError}
                  onclick={() => setPreferred(link.vendorId)}
                  >Set preferred</button
                >
              {/if}
            </td>
            <td class="col-action">
              <button
                type="button"
                class="icon-btn icon-btn-ghost icon-btn-xs"
                aria-label="Remove {vendorName(link.vendorId)}"
                disabled={busy || !!loadError}
                onclick={() => remove(link)}
              >
                <Icon name="close" size="sm" />
              </button>
            </td>
          </tr>
        {:else}
          <tr class="state-row">
            <td colspan="5"><p class="empty-state">No vendors yet.</p></td>
          </tr>
        {/each}
      {/if}
    </tbody>
  </table>
</div>

<style>
  .vendor-banner {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: 0 var(--space-16) var(--space-12);
  }
  .col-preferred {
    width: var(--table-col-md-width);
    text-align: right;
  }
  .text-input-sm {
    width: 100%;
    height: var(--control-height-sm);
  }

  /* Number field sm with prefix "$" (F3) for a cost */
  .money-field {
    position: relative;
  }
  .money-prefix {
    position: absolute;
    top: 50%;
    left: var(--space-8);
    transform: translateY(-50%);
    font-size: var(--text-sm);
    color: var(--text-muted);
    pointer-events: none;
  }
  .cost-input-sm {
    width: 100%;
    height: var(--control-height-sm);
    padding-left: calc(var(--space-8) + var(--space-12));
    text-align: right;
  }
</style>
