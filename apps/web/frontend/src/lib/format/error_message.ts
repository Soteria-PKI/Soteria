import { ApiRequestError } from "../api/ApiRequestError";

/** The message to show for an error thrown while calling the API. */
export function errorMessage(error: unknown): string {
  if (error instanceof ApiRequestError) {
    return error.message;
  }

  return "Something went wrong.";
}
