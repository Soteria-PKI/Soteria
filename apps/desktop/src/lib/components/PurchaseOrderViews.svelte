<script lang="ts">
  // View switch "Orders | To reorder" (SS-260), first item of page toolbar
  // on both views. A count shows once its view has loaded it.
  import { poList } from "$lib/state/purchaseOrderList.svelte";

  let { active }: { active: "orders" | "reorder" } = $props();

  const views = $derived([
    {
      value: "orders",
      label: "Orders",
      href: "/purchase-orders",
      count: poList.orderCount,
    },
    {
      value: "reorder",
      label: "To reorder",
      href: "/purchase-orders/reorder",
      count: poList.reorderCount,
    },
  ]);
</script>

<nav class="status-filter-bar" aria-label="Purchase order views">
  {#each views as view (view.value)}
    {@const current = view.value === active}
    <a
      class={["filter-btn", { active: current }]}
      href={view.href}
      aria-current={current ? "page" : undefined}
    >
      {view.label}
      {#if view.count !== null}
        <span class={["count-chip", { "count-chip-accent": current }]}
          >{view.count}</span
        >
      {/if}
    </a>
  {/each}
</nav>

<style>
  .filter-btn {
    text-decoration: none;
  }
</style>
