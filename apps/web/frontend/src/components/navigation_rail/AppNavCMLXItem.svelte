<!--
  @component

  An item of the portal's navigation ([`AppNavCMLX`](./AppNavCMLX.svelte)).

  Like m3-svelte's `NavCMLXItem`, it is either a link (give `href`) or a button (leave it out).

  @example
  ```svelte
  <AppNavCMLXItem
    variant="auto"
    text="Appointments"
    icon={iconCalendar}
    selected={router.route === Route.Appointments}
    onclick={() => router.navigate(Route.Appointments)}
  />
  ```
-->

<script lang="ts">
  import { NavCMLXItem } from "m3-svelte";
  import type { ComponentProps } from "svelte";

  /**
   * The props of m3-svelte's `NavCMLXItem`: `variant`, `icon`, `text`, `selected`, and the
   * attributes of either a link (with `href`) or a button.
   *
   * A type alias rather than an interface, since an interface can't extend that union.
   */
  type Props = ComponentProps<typeof NavCMLXItem>;

  const props: Props = $props();
</script>

<NavCMLXItem {...props} />
