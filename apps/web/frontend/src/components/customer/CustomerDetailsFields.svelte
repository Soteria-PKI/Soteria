<!--
  @component

  The customer's name, email and phone number, so staff can reach them. The last step of the
  [booking page](../../pages/customer/BookingPage.svelte); the email is also what they track their
  appointment with.

  @example
  ```svelte
  <CustomerDetailsFields bind:name bind:email bind:phoneNumber />
  ```
-->

<script lang="ts">
  import { TextField } from "m3-svelte";

  interface Props {
    name: string;
    email: string;
    /** Optional; `""` when left empty. */
    phoneNumber: string;
  }

  let {
    name = $bindable(),
    email = $bindable(),
    phoneNumber = $bindable(),
  }: Props = $props();
</script>

<div class="CustomerDetailsFields">
  <TextField label="Name" autocomplete="name" required bind:value={name} />
  <TextField
    label="Email"
    type="email"
    autocomplete="email"
    required
    bind:value={email}
  />
  <TextField
    label="Phone number (optional)"
    type="tel"
    autocomplete="tel"
    bind:value={phoneNumber}
  />
</div>

<style lang="scss">
  .CustomerDetailsFields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr));
    gap: 1rem;
  }
</style>
