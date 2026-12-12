<!--
  @component

  The web portal's root, mounted by `main.ts`. Customers book and track their appointments on the
  public routes, without logging in; staff use the portal under `/staff`.
-->

<script lang="ts">
  import "./sass/app.scss";
  import { Snackbar } from "m3-svelte";
  import { Route } from "./lib/router/Route";
  import { router } from "./lib/router/router.svelte";
  import CustomerShell from "./components/customer/CustomerShell.svelte";
  import StaffPortal from "./components/staff_portal/StaffPortal.svelte";
  import BookingPage from "./pages/customer/BookingPage.svelte";
  import TrackingPage from "./pages/customer/TrackingPage.svelte";
</script>

{#if router.isCustomerRoute}
  <CustomerShell>
    {#if router.route === Route.Tracking}
      <TrackingPage />
    {:else}
      <BookingPage />
    {/if}
  </CustomerShell>
{:else}
  <StaffPortal />
{/if}

<Snackbar />
