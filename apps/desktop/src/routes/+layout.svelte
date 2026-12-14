<script lang="ts">
import "$lib/styles/fonts.css";
import "$lib/styles/tokens.css";
import "$lib/styles/badges_pills.css";
import "$lib/styles/buttons_inputs.css";
import "$lib/styles/data_table.css";
import "$lib/styles/sidebar_nav.css";
import "$lib/styles/layout.css";

import SideMenu from "$lib/components/SideMenu.svelte";

let { children } = $props();
</script>

<main class="container">
  <SideMenu />
  <div class="page">
    {@render children()}
  </div>
</main>

<style>
  :global(body) {
    margin: 0;
    padding: 0;
    font-family: var(--font-sans);
    line-height: var(--line-height-normal);
    color: var(--text-body);
  }
  :global(button),
  :global(input),
  :global(select),
  :global(textarea) {
    font: inherit;
  }
  .container {
    display: flex;
    flex-direction: row;
  }
  /* Fill the space beside the side menu so pages can center their content */
  .page {
    flex: 1 1 0;
    min-width: 0;
  }
</style>
