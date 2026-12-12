import { AppointmentStatus } from "../enums/AppointmentStatus";
import type { AppointmentRequestResult } from "../types/AppointmentRequestResult";

/**
 * Whether the customer can still cancel the appointment: it is pending or approved and hasn't
 * started, matching the backend's `AppointmentScheduler::cancel`.
 */
export function isCancellable(
  appointment: AppointmentRequestResult,
  now: Date,
): boolean {
  const isOpen =
    appointment.status === AppointmentStatus.Pending ||
    appointment.status === AppointmentStatus.Approved;
  if (!isOpen) return false;

  return new Date(appointment.dateOccurring) > now;
}
