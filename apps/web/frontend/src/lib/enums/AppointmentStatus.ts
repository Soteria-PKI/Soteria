/**
 * Where an appointment is in its review, matching the backend's `AppointmentStatus`
 * ([`types/AppointmentStatus.ts`](../types/AppointmentStatus.ts)). A request from the desktop
 * app or the booking page starts as `Pending`; staff then approve or reject it from the
 * appointments page, and the customer can cancel it from the tracking page.
 */
export enum AppointmentStatus {
  /** Waiting for a staff member. */
  Pending = "pending",
  /** Accepted by a staff member. */
  Approved = "approved",
  /** Refused by a staff member, possibly with a reason. */
  Rejected = "rejected",
  /** Cancelled by the customer from the tracking page. */
  Cancelled = "cancelled",
}
