<!--
  @component

  One service on the [services page](../../pages/ServicesPage.svelte), with its duration, a switch
  to stop it from being requested, and a button to edit it.

  @example
  ```svelte
  <ServiceRow {service} onEdit={openEditor} onUpdate={update} />
  ```
-->

<script lang="ts">
  import { Button, Card, Switch } from "m3-svelte";
  import type { Service } from "../../lib/types/Service";
  import type { ServiceUpdate } from "../../lib/types/ServiceUpdate";

  interface Props {
    service: Service;
    onEdit: (service: Service) => void;
    onUpdate: (service: Service, update: ServiceUpdate) => void;
  }

  const { service, onEdit, onUpdate }: Props = $props();

  function changeIsActive(event: Event & { currentTarget: HTMLInputElement }) {
    onUpdate(service, { isActive: event.currentTarget.checked });
  }
</script>

<Card variant="outlined">
  <div class="ServiceRow">
    <div class="details">
      <span class="name">{service.name}</span>
      <span class="description">
        {service.durationMinutes} min
        {#if service.description}· {service.description}{/if}
      </span>
    </div>
    <label class="active">
      <Switch checked={service.isActive} onchange={changeIsActive} />
      Can be requested
    </label>
    <Button variant="text" onclick={() => onEdit(service)}>Edit</Button>
  </div>
</Card>

<style lang="scss">
  .ServiceRow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1rem 1.5rem;
  }

  .details {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 12rem;
  }

  .name {
    @apply --m3-title-medium;
  }

  .description {
    @apply --m3-body-medium;
    color: var(--m3c-on-surface-variant);
  }

  .active {
    @apply --m3-label-large;
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
</style>
