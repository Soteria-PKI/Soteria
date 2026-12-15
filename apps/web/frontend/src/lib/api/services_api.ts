import { apiRequest, HttpMethod } from "./api_client";
import type { Service } from "../types/Service";
import type { ServiceAvailability } from "../types/ServiceAvailability";

/** Every service, inactive ones included. */
export async function listServices(): Promise<Service[]> {
  return await apiRequest<Service[]>(HttpMethod.Get, "/services");
}

/** Shows or hides a service on the booking page. Administrators only. */
export async function setServiceAvailability(
  serviceId: number,
  availability: ServiceAvailability,
): Promise<void> {
  await apiRequest<void>(
    HttpMethod.Patch,
    `/services/${serviceId}/availability`,
    availability,
  );
}
