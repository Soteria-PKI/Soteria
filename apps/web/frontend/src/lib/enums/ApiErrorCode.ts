/**
 * What went wrong in an API call, matching the backend's `ApiErrorCode`
 * ([`types/ApiErrorCode.ts`](../types/ApiErrorCode.ts)). Read from the body of every error
 * response by [`apiRequest`](../api/api_client.ts).
 */
export enum ApiErrorCode {
  /** No valid session: the backend's staff routes, when logged out or the session expired. */
  Unauthenticated = "unauthenticated",
  /** Wrong `X-Api-Key`: only the desktop routes produce it. */
  InvalidApiKey = "invalidApiKey",
  /** Wrong username or password, from the login route. */
  InvalidCredentials = "invalidCredentials",
  /** An internal user called an administrator route. */
  Forbidden = "forbidden",
  /** The appointment, account or service no longer exists. */
  NotFound = "notFound",
  /** The sent content is invalid, such as an empty name. */
  Validation = "validation",
  /**
   * An appointment can't be booked, cancelled, approved or rejected; details in
   * `ApiRequestError.conflict`.
   */
  ScheduleConflict = "scheduleConflict",
  /** The server failed. Also used by [`apiRequest`](../api/api_client.ts) when unreachable. */
  Internal = "internal",
}
