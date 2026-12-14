<script lang="ts">
  let { children } = $props();
</script>

<!-- List draws its own page-top toolbar; a detail page has a Page header. -->
<section class="po-screen page-scroll">
  {@render children()}
</section>

<style>
  /* Full-screen scroll container */
  .po-screen {
    background: var(--bg-page);
  }
</style>
