import { apiRequest, HttpMethod } from "./api_client";
import type { NewStaffAccount } from "../types/NewStaffAccount";
import type { StaffAccount } from "../types/StaffAccount";
import type { StaffAccountUpdate } from "../types/StaffAccountUpdate";

/** Administrators only. */
export async function listStaff(): Promise<StaffAccount[]> {
  return await apiRequest<StaffAccount[]>(HttpMethod.Get, "/staff");
}

/** Administrators only. */
export async function createStaffAccount(
  newAccount: NewStaffAccount,
): Promise<StaffAccount> {
  return await apiRequest<StaffAccount>(HttpMethod.Post, "/staff", newAccount);
}

/** Administrators only. */
export async function updateStaffAccount(
  accountId: number,
  update: StaffAccountUpdate,
): Promise<StaffAccount> {
  return await apiRequest<StaffAccount>(
    HttpMethod.Patch,
    `/staff/${accountId}`,
    update,
  );
}
