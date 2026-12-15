<script lang="ts" module>
  /** One printed line: a service prints as one row, without its parts. */
  export type PrintRow = {
    key: string;
    name: string;
    sub: string;
    quantity: number;
    unitPrice: number;
    discount: number;
    total: number;
  };
</script>

<script lang="ts">
  // Quote or invoice of a service order on paper (SS-266, Q40). Black on
  // white, US Letter. Never cost, margin or internal notes. Only print shows
  // it (`print.css` keeps `.print-area` alone on paper).
  import { formatMoney } from "$lib/services";
  import { discountText, discountsText, taxLabel } from "$lib/serviceOrderPrices";
  import type { Customer } from "$lib/types/Customer";
  import type { OrderTotals } from "$lib/types/OrderTotals";

  let {
    title,
    shopName,
    address,
    orderId,
    date,
    customer,
    notes,
    rows,
    totals,
  }: {
    title: "Quote" | "Invoice";
    /** Empty until shop settings have a name. */
    shopName: string;
    address: string;
    orderId: number;
    date: string;
    customer: Customer | null;
    /** Receipt notes. */
    notes: string;
    rows: PrintRow[];
    totals: OrderTotals | null;
  } = $props();

  const phone = $derived(customer?.phoneNumber?.trim() ?? "");
  const email = $derived(customer?.email?.trim() ?? "");
</script>

<div class="print-area order-print">
  <div class="print-top">
    <div>
      <h1 class="print-heading">{shopName}</h1>
      {#if address}<p class="print-address">{address}</p>{/if}
    </div>
    <h1 class="print-heading">{title}</h1>
  </div>

  <dl class="print-kv">
    <div>
      <dt>Order</dt>
      <dd>Service order #{orderId}</dd>
    </div>
    {#if date}
      <div>
        <dt>Date</dt>
        <dd>{date}</dd>
      </div>
    {/if}
    {#if customer}
      <div>
        <dt>Customer</dt>
        <dd>{customer.name}</dd>
      </div>
    {/if}
    {#if phone}
      <div>
        <dt>Phone</dt>
        <dd>{phone}</dd>
      </div>
    {/if}
    {#if email}
      <div>
        <dt>Email</dt>
        <dd>{email}</dd>
      </div>
    {/if}
  </dl>

  {#if notes}
    <div class="print-notes">
      <span class="input-label">Notes</span>
      <p>{notes}</p>
    </div>
  {/if}

  <table class="print-lines">
    <thead>
      <tr>
        <th>Description</th>
        <th class="col-qty">Qty</th>
        <th class="col-money">Unit price</th>
        <th class="col-money">Discount</th>
        <th class="col-money">Total</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.key)}
        <tr>
          <td>
            <span class="print-name">{row.name}</span>
            {#if row.sub}<span class="print-sub">{row.sub}</span>{/if}
          </td>
          <td class="col-qty">{row.quantity}</td>
          <td class="col-money">{formatMoney(row.unitPrice)}</td>
          <td class="col-money">{discountText(row.discount)}</td>
          <td class="col-money">{formatMoney(row.total)}</td>
        </tr>
      {/each}
    </tbody>
  </table>

  {#if totals}
    <dl class="print-kv print-totals">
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
  {/if}
</div>

<style>
  .order-print {
    display: none;
  }
  @media print {
    .order-print {
      display: flex;
      flex-direction: column;
      gap: var(--space-24);
      font-size: var(--text-sm);
    }
  }
  .print-top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--space-16);
  }
  .print-heading {
    margin: 0;
    font-size: var(--text-xl);
    font-weight: var(--font-weight-bold);
  }
  .print-address {
    margin: var(--space-4) 0 0;
    white-space: pre-line;
  }
  /* Key-value rows (C17), box plain, 248 wide */
  .print-kv {
    width: 248px;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }
  .print-kv div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-12);
  }
  .print-kv dd {
    margin: 0;
    font-weight: var(--font-weight-semibold);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .print-totals {
    align-self: flex-end;
  }
  .print-notes p {
    margin: var(--space-4) 0 0;
  }
  .print-lines {
    table-layout: fixed;
  }
  .print-lines th {
    text-align: left;
  }
  .print-lines .col-qty {
    width: var(--table-col-narrow-width);
  }
  .print-lines .col-money {
    width: var(--table-col-money-width);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .print-name {
    display: block;
    font-weight: var(--font-weight-semibold);
  }
  .print-sub {
    display: block;
    font-size: var(--text-xs);
  }
</style>
