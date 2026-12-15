<!--
  @component

  Lets administrators create staff accounts and change their role or turn them off. Shown by
  `StaffPortal` for [`Route.Staff`](../lib/router/Route.ts), to administrators only.
-->

<script lang="ts">
  import { Button, snackbar } from "m3-svelte";
  import { onMount } from "svelte";
  import {
    createStaffAccount,
    listStaff,
    updateStaffAccount,
  } from "../lib/api/staff_api";
  import { errorMessage } from "../lib/format/error_message";
  import { session } from "../lib/state/session.svelte";
  import NewStaffAccountDialog from "../components/staff/NewStaffAccountDialog.svelte";
  import StaffAccountRow from "../components/staff/StaffAccountRow.svelte";
  import type { NewStaffAccount } from "../lib/types/NewStaffAccount";
  import type { StaffAccount } from "../lib/types/StaffAccount";
  import type { StaffAccountUpdate } from "../lib/types/StaffAccountUpdate";

  let accounts = $state<StaffAccount[]>([]);
  let accountsError = $state<string | null>(null);
  let isNewAccountDialogOpen = $state(false);

  onMount(() => {
    load();
  });

  async function load() {
    try {
      accounts = await listStaff();
      accountsError = null;
    } catch (error) {
      accountsError = errorMessage(error);
    }
  }

  async function create(newAccount: NewStaffAccount): Promise<boolean> {
    try {
      const account = await createStaffAccount(newAccount);

      snackbar(`${account.username} can now log in.`);
      await load();
      return true;
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
      return false;
    }
  }

  async function update(
    account: StaffAccount,
    accountUpdate: StaffAccountUpdate,
  ) {
    try {
      await updateStaffAccount(account.id, accountUpdate);
    } catch (error) {
      snackbar(errorMessage(error), undefined, true);
    }

    await load();
  }
</script>

<section class="StaffPage">
  <header>
    <h1>Staff</h1>
    <Button variant="filled" onclick={() => (isNewAccountDialogOpen = true)}
      >New account</Button
    >
  </header>

  {#if accountsError}
    <p class="message">{accountsError}</p>
  {/if}

  <ul>
    {#each accounts as account (account.id)}
      <li>
        <StaffAccountRow
          {account}
          isCurrentAccount={account.id === session.account?.id}
          onUpdate={update}
        />
      </li>
    {/each}
  </ul>
</section>

<NewStaffAccountDialog bind:open={isNewAccountDialogOpen} onCreate={create} />

<style lang="scss">
  .StaffPage {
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
