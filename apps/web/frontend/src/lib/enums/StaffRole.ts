/**
 * What a staff member may do, matching the backend's `StaffRole`
 * ([`types/StaffRole.ts`](../types/StaffRole.ts)). Set by an administrator on the staff page.
 */
export enum StaffRole {
  /** Can approve and reject appointments. */
  Internal = "internal",
  /** Can also manage staff accounts and services. */
  Administrator = "administrator",
}
