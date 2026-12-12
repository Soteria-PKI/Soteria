import { session } from "../state/session.svelte";
import { apiRequest, HttpMethod } from "./api_client";
import type { LoginCredentials } from "../types/LoginCredentials";
import type { StaffAccount } from "../types/StaffAccount";

/** Logs in and stores the account in [`session`](../state/session.svelte.ts). */
export async function logIn(
  credentials: LoginCredentials,
): Promise<StaffAccount> {
  const account = await apiRequest<StaffAccount>(
    HttpMethod.Post,
    "/auth/login",
    credentials,
  );

  session.set(account);
  return account;
}

export async function logOut() {
  await apiRequest<void>(HttpMethod.Post, "/auth/logout");

  session.clear();
}

/**
 * Restores the session at startup from the session cookie. A missing or expired session leaves
 * [`session`](../state/session.svelte.ts) empty, which shows the login page.
 */
export async function restoreSession() {
  try {
    const account = await apiRequest<StaffAccount>(HttpMethod.Get, "/auth/me");

    session.set(account);
  } catch {
    session.clear();
  }
}
