<!--
  @component

  The staff side of the portal, shown by `App.svelte` on the `/staff` routes: the login page while
  nobody is logged in, then the navigation and the current staff page.
-->

<script lang="ts">
  import { onMount } from "svelte";
  import { restoreSession } from "../../lib/api/auth_api";
  import { Route } from "../../lib/router/Route";
  import { router } from "../../lib/router/router.svelte";
  import { session } from "../../lib/state/session.svelte";
  import AppNavigationRail from "../navigation_rail/AppNavCMLX.svelte";
  import AppointmentsPage from "../../pages/AppointmentsPage.svelte";
  import LoginPage from "../../pages/LoginPage.svelte";
  import ServicesPage from "../../pages/ServicesPage.svelte";
  import StaffPage from "../../pages/StaffPage.svelte";

  onMount(() => {
    restoreSession();
  });
</script>

{#if !session.isRestored}
  <!-- Nothing until the session cookie is checked, so the login page doesn't flash. -->
{:else if session.account === null}
  <LoginPage />
{:else}
  <div class="StaffPortal">
    <AppNavigationRail />
    <main>
      {#if router.route === Route.Staff && session.isAdministrator}
        <StaffPage />
      {:else if router.route === Route.Services && session.isAdministrator}
        <ServicesPage />
      {:else}
        <AppointmentsPage />
      {/if}
    </main>
  </div>
{/if}

<style lang="scss">
  .StaffPortal {
    display: flex;
    height: 100%;

    /* Where `NavCMLX`'s "auto" variant turns into a bar, keep it at the bottom. */
    @media (width < 52.5rem) {
      flex-direction: column-reverse;
    }
  }

  main {
    flex: 1;
    overflow-y: auto;
    padding: 1.5rem;
    background-color: var(--m3c-surface);
  }
</style>
