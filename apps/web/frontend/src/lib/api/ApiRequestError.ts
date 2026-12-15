import { ApiErrorCode } from "../enums/ApiErrorCode";
import type { ScheduleConflict } from "../types/ScheduleConflict";

/**
 * A failed API call, thrown by [`apiRequest`](./api_client.ts). Its `message` can be shown to the
 * user as is.
 */
export class ApiRequestError extends Error {
  readonly code: `${ApiErrorCode}`;
  /** Set when `code` is `ApiErrorCode.ScheduleConflict`. */
  readonly conflict: ScheduleConflict | null;

  constructor(
    code: `${ApiErrorCode}`,
    message: string,
    conflict: ScheduleConflict | null = null,
  ) {
    super(message);
    this.name = "ApiRequestError";
    this.code = code;
    this.conflict = conflict;
  }
}
