import { StaffRole } from "../enums/StaffRole";
import type { StaffAccount } from "../types/StaffAccount";

/**
 * The logged-in staff member. Filled by [`auth_api.ts`](../api/auth_api.ts) and cleared by
 * [`apiRequest`](../api/api_client.ts) when the session expires; `StaffPortal` shows the login page
 * while it is empty.
 */
class Session {
  account = $state<StaffAccount | null>(null);
  /** Whether the startup check of the session cookie is done. */
  isRestored = $state(false);

  isAdministrator = $derived(this.account?.role === StaffRole.Administrator);

  set(account: StaffAccount) {
    this.account = account;
    this.isRestored = true;
  }

  clear() {
    this.account = null;
    this.isRestored = true;
  }
}

export const session = new Session();
