<!--
  @component

  The form an administrator fills on the [staff page](../../pages/StaffPage.svelte) to create a
  staff account. It closes only once `onCreate` reports success, so a taken username can be fixed.

  @example
  ```svelte
  <NewStaffAccountDialog bind:open onCreate={create} />
  ```
-->

<script lang="ts">
  import { Button, Dialog, Select, TextField } from "m3-svelte";
  import { StaffRole } from "../../lib/enums/StaffRole";
  import { staffRoleLabel } from "../../lib/format/labels";
  import type { NewStaffAccount } from "../../lib/types/NewStaffAccount";

  interface Props {
    open: boolean;
    /** Creates the account, resolving to whether it worked. */
    onCreate: (newAccount: NewStaffAccount) => Promise<boolean>;
  }

  let { open = $bindable(), onCreate }: Props = $props();

  let username = $state("");
  let password = $state("");
  let role = $state<string>(StaffRole.Internal);

  let isSaving = $state(false);

  const formId = $props.id();
  const roleOptions = Object.values(StaffRole).map((role) => ({
    text: staffRoleLabel(role),
    value: role,
  }));

  async function create(event: SubmitEvent) {
    event.preventDefault();
    isSaving = true;

    const isCreated = await onCreate({
      username,
      password,
      role: role as StaffRole,
    });
    isSaving = false;
    if (!isCreated) return;

    username = "";
    password = "";
    role = StaffRole.Internal;
    open = false;
  }
</script>

<Dialog headline="New staff account" bind:open>
  <form id={formId} class="NewStaffAccountDialog" onsubmit={create}>
    <TextField
      label="Username"
      bind:value={username}
      required
      autocomplete="off"
    />
    <TextField
      label="Password"
      bind:value={password}
      type="password"
      required
      autocomplete="new-password"
    />
    <Select label="Role" options={roleOptions} bind:value={role} width="100%" />
  </form>
  {#snippet buttons()}
    <Button variant="text" onclick={() => (open = false)}>Cancel</Button>
    <Button variant="filled" form={formId} disabled={isSaving}>Create</Button>
  {/snippet}
</Dialog>

<style lang="scss">
  .NewStaffAccountDialog {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
</style>
