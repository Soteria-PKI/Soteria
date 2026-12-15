<!--
  @component

  The services a customer can book, as cards to pick one from. The first step of the
  [booking page](../../pages/customer/BookingPage.svelte).

  @example
  ```svelte
  <ServicePicker {services} bind:selectedServiceId />
  ```
-->

<script lang="ts">
  import { Card } from "m3-svelte";
  import { formatDuration } from "../../lib/format/date_format";
  import { formatMoney } from "../../lib/format/money_format";
  import type { Service } from "../../lib/types/Service";

  interface Props {
    services: Service[];
    /** The picked service's id, or `null` while none is. */
    selectedServiceId: number | null;
  }

  let { services, selectedServiceId = $bindable() }: Props = $props();
</script>

<ul class="ServicePicker">
  {#each services as service (service.id)}
    {@const isSelected = service.id === selectedServiceId}
    <li>
      <Card
        variant={isSelected ? "filled" : "outlined"}
        aria-pressed={isSelected}
        onclick={() => (selectedServiceId = service.id)}
      >
        <span class="service">
          <span class="name">{service.name}</span>
          <span class="duration">
            {formatDuration(service.durationMinutes)}
            {#if service.price !== null}· {formatMoney(service.price)}{/if}
          </span>
          {#if service.description}
            <span class="description">{service.description}</span>
          {/if}
        </span>
      </Card>
    </li>
  {/each}
</ul>

<style lang="scss">
  .ServicePicker {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
    gap: 0.75rem;
    margin: 0;
    padding: 0;
    list-style: none;

    li {
      display: flex;

      > :global(*) {
        flex: 1;
      }
    }
  }

  .service {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    text-align: start;
  }

  .name {
    @apply --m3-title-medium;
  }

  .duration {
    @apply --m3-label-large;
    color: var(--m3c-primary);
  }

  .description {
    @apply --m3-body-medium;
    color: var(--m3c-on-surface-variant);
  }
</style>
