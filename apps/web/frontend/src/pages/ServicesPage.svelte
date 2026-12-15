<!--
  @component

  Lists the services sent by the desktop app and lets administrators show or hide each one on the
  booking page. Shown by `StaffPortal` for [`Route.Services`](../lib/router/Route.ts), to
  administrators only.
-->

<script lang="ts">
  import { snackbar } from "m3-svelte";
  import { onMount } from "svelte";
  import {
    listServices,
    setServiceAvailability,
  } from "../lib/api/services_api";
  import { errorMessage } from "../lib/format/error_message";
  import ServiceRow from "../components/services/ServiceRow.svelte";
  import type { Service } from "../lib/types/Service";

  let services = $state<Service[]>([]);
  let servicesError = $state<string | null>(null);

  onMount(() => {
    load();
  });

  async function load() {
    try {
      services = await listServices();
      servicesError = null;
    } catch (error) {
      servicesError = errorMessage(error);
    }
  }

  async function changeAvailability(service: Service, isActive: boolean) {
    try {
      await setServiceAvailability(service.id, { isActive });
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
    }

    await load();
  }
</script>

<section class="ServicesPage">
  <header>
    <h1>Services</h1>
  </header>

  <p class="message">
    Services come from the Soteria desktop app. Turn a service off to hide it from booking.
  </p>

  {#if servicesError}
    <p class="message">{servicesError}</p>
  {:else if services.length === 0}
    <p class="message">No services yet: publish one in the desktop app.</p>
  {/if}

  <ul>
    {#each services as service (service.id)}
      <li>
        <ServiceRow {service} onAvailabilityChange={changeAvailability} />
      </li>
    {/each}
  </ul>
</section>

<style lang="scss">
  .ServicesPage {
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    max-width: 60rem;

    header {
      display: flex;
      align-items: center;
      justify-content: space-between;
    }

    h1 {
      @apply --m3-headline-medium;
      margin: 0;
    }

    ul {
      display: flex;
      flex-direction: column;
      gap: 0.75rem;
      margin: 0;
      padding: 0;
      list-style: none;
    }
  }

  .message {
    margin: 0;
    color: var(--m3c-on-surface-variant);
  }
</style>
