<!--
  @component

  Lets administrators add the services customers can request from the desktop app, change their
  duration and stop them from being requested. Shown by `StaffPortal` for
  [`Route.Services`](../lib/router/Route.ts), to administrators only.
-->

<script lang="ts">
  import { Button, snackbar } from "m3-svelte";
  import { onMount } from "svelte";
  import {
    createService,
    listServices,
    updateService,
  } from "../lib/api/services_api";
  import { errorMessage } from "../lib/format/error_message";
  import ServiceDialog from "../components/services/ServiceDialog.svelte";
  import ServiceRow from "../components/services/ServiceRow.svelte";
  import type { NewService } from "../lib/types/NewService";
  import type { Service } from "../lib/types/Service";
  import type { ServiceUpdate } from "../lib/types/ServiceUpdate";

  let services = $state<Service[]>([]);
  let editedService = $state<Service | null>(null);
  let servicesError = $state<string | null>(null);
  let isDialogOpen = $state(false);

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

  function openEditor(service: Service | null) {
    editedService = service;
    isDialogOpen = true;
  }

  async function save(fields: NewService): Promise<boolean> {
    try {
      if (editedService === null) {
        await createService(fields);
      } else {
        await updateService(editedService.id, fields);
      }

      await load();
      return true;
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
      return false;
    }
  }

  async function update(service: Service, serviceUpdate: ServiceUpdate) {
    try {
      await updateService(service.id, serviceUpdate);
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
    }

    await load();
  }
</script>

<section class="ServicesPage">
  <header>
    <h1>Services</h1>
    <Button variant="filled" onclick={() => openEditor(null)}
      >New service</Button
    >
  </header>

  {#if servicesError}
    <p class="message">{servicesError}</p>
  {:else if services.length === 0}
    <p class="message">No services yet: add one so customers can request it.</p>
  {/if}

  <ul>
    {#each services as service (service.id)}
      <li>
        <ServiceRow {service} onEdit={openEditor} onUpdate={update} />
      </li>
    {/each}
  </ul>
</section>

<ServiceDialog bind:open={isDialogOpen} service={editedService} onSave={save} />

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
    color: var(--m3c-on-surface-variant);
  }
</style>
