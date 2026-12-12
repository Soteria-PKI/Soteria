import { ApiErrorCode } from "../enums/ApiErrorCode";
import { session } from "../state/session.svelte";
import { ApiRequestError } from "./ApiRequestError";
import type { ApiErrorBody } from "../types/ApiErrorBody";

/** The HTTP methods the API uses. */
export enum HttpMethod {
  Get = "GET",
  Post = "POST",
  Patch = "PATCH",
}

/** The status the backend answers with when there's no body, such as after logging out. */
const NO_CONTENT_STATUS = 204;

/**
 * Calls the backend's API (under `/api`, forwarded by Vite's dev server) and returns its JSON
 * response.
 *
 * Throws an [`ApiRequestError`](./ApiRequestError.ts) when the call fails. When the session has
 * expired, it also clears [`session`](../state/session.svelte.ts), which shows the login page.
 */
export async function apiRequest<T>(
  method: `${HttpMethod}`,
  path: string,
  body?: unknown,
): Promise<T> {
  const headers: Record<string, string> = {};
  let requestBody: string | undefined;
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
    requestBody = JSON.stringify(body);
  }

  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers,
      body: requestBody,
    });
  } catch {
    throw new ApiRequestError(
      ApiErrorCode.Internal,
      "The server can't be reached.",
    );
  }

  if (!response.ok) {
    throw await toRequestError(response);
  }

  if (response.status === NO_CONTENT_STATUS) {
    return undefined as T;
  }

  return (await response.json()) as T;
}

/** Reads the [`ApiErrorBody`](../types/ApiErrorBody.ts) of a failed response. */
async function toRequestError(response: Response): Promise<ApiRequestError> {
  let errorBody: ApiErrorBody;
  try {
    errorBody = (await response.json()) as ApiErrorBody;
  } catch {
    return new ApiRequestError(
      ApiErrorCode.Internal,
      `The server answered with ${response.status}.`,
    );
  }

  if (errorBody.code === ApiErrorCode.Unauthenticated) {
    session.clear();
  }

  return new ApiRequestError(
    errorBody.code,
    errorBody.message,
    errorBody.conflict,
  );
}
