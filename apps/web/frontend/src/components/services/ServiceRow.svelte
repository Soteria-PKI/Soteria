<!--
  @component

  One service on the [services page](../../pages/ServicesPage.svelte), with its category, duration,
  price and version from the desktop app, and a switch to show or hide it on the booking page.

  @example
  ```svelte
  <ServiceRow {service} onAvailabilityChange={changeAvailability} />
  ```
-->

<script lang="ts">
  import { Card, Switch } from "m3-svelte";
  import { formatMoney } from "../../lib/format/money_format";
  import type { Service } from "../../lib/types/Service";

  interface Props {
    service: Service;
    onAvailabilityChange: (service: Service, isActive: boolean) => void;
  }

  const { service, onAvailabilityChange }: Props = $props();

  function changeIsActive(event: Event & { currentTarget: HTMLInputElement }) {
    onAvailabilityChange(service, event.currentTarget.checked);
  }
</script>

<Card variant="outlined">
  <div class="ServiceRow">
    <div class="details">
      <span class="name">{service.name}</span>
      {#if service.categoryName}
        <span class="category">{service.categoryName}</span>
      {/if}
    </div>
    <span class="duration">{service.durationMinutes} min</span>
    {#if service.price !== null}
      <span class="price">{formatMoney(service.price)}</span>
    {/if}
    {#if service.versionNumber !== null}
      <span class="version">v{service.versionNumber}</span>
    {/if}
    <label class="active">
      <Switch checked={service.isActive} onchange={changeIsActive} />
      Available
    </label>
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

  .category,
  .duration,
  .version {
    @apply --m3-body-medium;
    color: var(--m3c-on-surface-variant);
  }

  .price,
  .active {
    @apply --m3-label-large;
  }

  .active {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
</style>
