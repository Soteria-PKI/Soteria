<script lang="ts">
  let { children } = $props();
</script>

<!-- List draws its own page-top toolbar; a detail page has a Page header. -->
<section class="po-screen">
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
</style>
