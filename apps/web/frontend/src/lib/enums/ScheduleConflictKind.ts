/**
 * Why an appointment can't be booked, cancelled or decided on: the `kind` of the backend's
 * `ScheduleConflict` ([`types/ScheduleConflict.ts`](../types/ScheduleConflict.ts)), set on an
 * [`ApiRequestError`](../api/ApiRequestError.ts)'s `conflict`.
 */
export enum ScheduleConflictKind {
  /** The date has passed: when booking, approving or cancelling. */
  InThePast = "inThePast",
  /** The service doesn't exist or was deactivated, when booking. */
  ServiceUnavailable = "serviceUnavailable",
  /** Another approved appointment shares some of its time, when approving. */
  OverlapsAppointment = "overlapsAppointment",
  /** An approved appointment already takes the time, when booking. */
  SlotTaken = "slotTaken",
  /** Someone already decided on it, when approving or rejecting. */
  AlreadyDecided = "alreadyDecided",
  /** It was rejected or already cancelled, when cancelling. */
  NotCancellable = "notCancellable",
}
