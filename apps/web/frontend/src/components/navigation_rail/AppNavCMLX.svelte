<!--
  @component

  The portal's navigation, shown by `StaffPortal` beside every staff page once logged in: a rail on wide
  screens and a bar on narrow ones. The staff and services pages are listed for administrators
  only.
-->

<script lang="ts">
  import { NavCMLX } from "m3-svelte";
  import iconCalendar from "@ktibow/iconset-material-symbols/calendar-today";
  import iconGroup from "@ktibow/iconset-material-symbols/group";
  import iconLogout from "@ktibow/iconset-material-symbols/logout";
  import iconServices from "@ktibow/iconset-material-symbols/design-services";
  import { logOut } from "../../lib/api/auth_api";
  import { Route } from "../../lib/router/Route";
  import { router } from "../../lib/router/router.svelte";
  import { session } from "../../lib/state/session.svelte";
  import AppNavCMLXItem from "./AppNavCMLXItem.svelte";
</script>

<div class="AppNavigationRail">
  <NavCMLX variant="auto">
    <AppNavCMLXItem
      variant="auto"
      text="Appointments"
      icon={iconCalendar}
      selected={router.route === Route.Appointments}
      onclick={() => router.navigate(Route.Appointments)}
    />
    {#if session.isAdministrator}
      <AppNavCMLXItem
        variant="auto"
        text="Staff"
        icon={iconGroup}
        selected={router.route === Route.Staff}
        onclick={() => router.navigate(Route.Staff)}
      />
      <AppNavCMLXItem
        variant="auto"
        text="Services"
        icon={iconServices}
        selected={router.route === Route.Services}
        onclick={() => router.navigate(Route.Services)}
      />
    {/if}
    <AppNavCMLXItem
      variant="auto"
      text="Log out"
      icon={iconLogout}
      selected={false}
      onclick={logOut}
    />
  </NavCMLX>
</div>

<style lang="scss">
  .AppNavigationRail {
    height: 100%;
    position: relative;
  }
</style>
