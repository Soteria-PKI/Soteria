<script lang="ts">
  import { page } from "$app/state";

  let { children } = $props();

  // The list draws its own page-top toolbar; any sub-route (an individual
  // purchase order) shows a return button instead.
  const onList = $derived(page.route.id === "/purchase-orders");
</script>

<section class="po-screen">
  {#if !onList}
    <div class="table-toolbar po-toolbar">
      <a class="btn btn-primary" href="/purchase-orders">
        ← Return to purchase orders
      </a>
    </div>
  {/if}

  {@render children()}
</section>

<style>
  /* Full-screen scroll container */
  .po-screen {
    width: 100%;
    height: 100vh;
    height: 100dvh;
    overflow-x: hidden;
    overflow-y: auto;
    box-sizing: border-box;
    background: var(--bg-page);
  }

  /* Toolbar stays pinned to the top of the screen */
  .po-toolbar {
    position: sticky;
    top: 0;
    z-index: var(--z-sticky);
  }
</style>
