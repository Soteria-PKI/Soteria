<!--
  @component

  One staff account on the [staff page](../../pages/StaffPage.svelte), where an administrator can
  change its role and turn it on or off. The logged-in administrator's own row can't be changed, so
  they can't lock themselves out.

  @example
  ```svelte
  <StaffAccountRow {account} isCurrentAccount={false} onUpdate={update} />
  ```
-->

<script lang="ts">
  import { Card, Select, Switch } from "m3-svelte";
  import { StaffRole } from "../../lib/enums/StaffRole";
  import { formatDateTime } from "../../lib/format/date_format";
  import { staffRoleLabel } from "../../lib/format/labels";
  import type { StaffAccount } from "../../lib/types/StaffAccount";
  import type { StaffAccountUpdate } from "../../lib/types/StaffAccountUpdate";

  interface Props {
    account: StaffAccount;
    /** Whether this is the logged-in administrator's account. */
    isCurrentAccount: boolean;
    onUpdate: (account: StaffAccount, update: StaffAccountUpdate) => void;
  }

  const { account, isCurrentAccount, onUpdate }: Props = $props();

  const roles: string[] = Object.values(StaffRole);
  const roleOptions = Object.values(StaffRole).map((role) => ({
    text: staffRoleLabel(role),
    value: role,
  }));

  function changeRole(event: Event & { currentTarget: HTMLSelectElement }) {
    const role = event.currentTarget.value;
    if (!roles.includes(role)) return;

    onUpdate(account, { role: role as StaffRole });
  }

  function changeIsActive(event: Event & { currentTarget: HTMLInputElement }) {
    onUpdate(account, { isActive: event.currentTarget.checked });
  }
</script>

<Card variant="outlined">
  <div class="StaffAccountRow">
    <div class="identity">
      <span class="username">{account.username}</span>
      <span class="since">
        {#if isCurrentAccount}You ·{/if}
        Since {formatDateTime(account.dateCreated)}
      </span>
    </div>
    <Select
      label="Role"
      options={roleOptions}
      value={account.role}
      disabled={isCurrentAccount}
      onchange={changeRole}
    />
    <label class="active">
      <Switch
        checked={account.isActive}
        disabled={isCurrentAccount}
        onchange={changeIsActive}
      />
      Active
    </label>
  </div>
</Card>

<style lang="scss">
  .StaffAccountRow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1rem 1.5rem;
  }

  .identity {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 12rem;
  }

  .username {
    @apply --m3-title-medium;
  }

  .since {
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
