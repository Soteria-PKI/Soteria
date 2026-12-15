<script lang="ts">
  // Totals card of a service order (SS-266): Key-value rows (C17, plain).
  // Cost rows only with "Show cost" (Q39).
  import { formatMoney } from "$lib/services";
  import {
    discountsText,
    moneyText,
    percentText,
    taxLabel,
  } from "$lib/serviceOrderPrices";
  import type { OrderTotals } from "$lib/types/OrderTotals";

  let {
    totals,
    showCost = false,
  }: {
    /** Null while first totals load. */
    totals: OrderTotals | null;
    showCost?: boolean;
  } = $props();
</script>

<aside class="card card-pad-md totals-card">
  <h2 class="card-title">Totals</h2>
  {#if totals}
    <dl class="kv-rows">
      <div>
        <dt>Subtotal</dt>
        <dd>{formatMoney(totals.subtotal)}</dd>
      </div>
      <div>
        <dt>Discounts</dt>
        <dd>{discountsText(totals.discounts)}</dd>
      </div>
      {#each totals.taxes as tax (tax.taxClassId)}
        <div>
          <dt>{taxLabel(tax)}</dt>
          <dd>{formatMoney(tax.amount)}</dd>
        </div>
      {/each}
      <div>
        <dt>Total</dt>
        <dd>{formatMoney(totals.total)}</dd>
      </div>
    </dl>
    {#if showCost}
      <hr />
      <dl class="kv-rows">
        <div>
          <dt>Total cost</dt>
          <dd>{formatMoney(totals.totalCost)}</dd>
        </div>
        <div>
          <dt>Margin</dt>
          <dd>{moneyText(totals.margin)}</dd>
        </div>
        <div>
          <dt>Margin %</dt>
          <dd>{percentText(totals.marginPercent)}</dd>
        </div>
      </dl>
    {/if}
  {:else}
    <p class="empty-state">Loading…</p>
  {/if}
</aside>

<style>
  .totals-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }
  .totals-card .card-title,
  .totals-card .empty-state {
    margin: 0;
  }
  /* Key-value rows (C17), box plain */
  .kv-rows {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
    font-size: var(--text-sm);
  }
  .kv-rows div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-12);
  }
  .kv-rows dt {
    color: var(--text-body);
  }
  .kv-rows dd {
    margin: 0;
    font-weight: var(--font-weight-semibold);
    color: var(--text-title);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* Divider (N8) */
  hr {
    width: 100%;
    margin: 0;
    border: none;
    border-top: var(--border-width) solid var(--border-color);
  }
</style>
