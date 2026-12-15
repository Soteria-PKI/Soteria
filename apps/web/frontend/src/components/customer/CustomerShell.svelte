<!--
  @component

  The frame of the customers' pages, shown by `App.svelte` on the public routes: a top bar to go
  between booking and tracking, with a discreet link to the staff portal, around the page.

  @example
  ```svelte
  <CustomerShell>
    <BookingPage />
  </CustomerShell>
  ```
-->

<script lang="ts">
  import { Button } from "m3-svelte";
  import { Route } from "../../lib/router/Route";
  import { router } from "../../lib/router/router.svelte";
  import type { Snippet } from "svelte";

  interface Props {
    /** The current customer page. */
    children: Snippet;
  }

  const { children }: Props = $props();

  /** Opens the staff portal without reloading the page. */
  function openStaffPortal(event: MouseEvent) {
    event.preventDefault();
    router.navigate(Route.Appointments);
  }
</script>

<div class="CustomerShell">
  <header>
    <span class="brand">Soteria</span>
    <nav aria-label="Appointments">
      <Button
        variant={router.route === Route.Booking ? "tonal" : "text"}
        onclick={() => router.navigate(Route.Booking)}>Book</Button
      >
      <Button
        variant={router.route === Route.Tracking ? "tonal" : "text"}
        onclick={() => router.navigate(Route.Tracking)}
        >Track my appointment</Button
      >
    </nav>
  </header>

  <main>
    {@render children()}
  </main>

  <footer>
    <a href={Route.Appointments} onclick={openStaffPortal}>Staff login</a>
  </footer>
</div>

<style lang="scss">
  .CustomerShell {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    background-color: var(--m3c-surface);
    color: var(--m3c-on-surface);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem 1rem;
    padding: 0.75rem 1rem;
    background-color: var(--m3c-surface-container);
  }

  .brand {
    @apply --m3-title-large;
    color: var(--m3c-primary);
  }

  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }

  main {
    flex: 1;
    box-sizing: border-box;
    width: 100%;
    max-width: 44rem;
    margin: 0 auto;
    padding: 1.5rem 1rem;
  }

  footer {
    @apply --m3-body-small;
    padding: 1rem;
    text-align: center;

    a {
      color: var(--m3c-on-surface-variant);
    }
  }
</style>
