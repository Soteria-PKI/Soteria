import { apiRequest, HttpMethod } from "./api_client";
import type { NewService } from "../types/NewService";
import type { Service } from "../types/Service";
import type { ServiceUpdate } from "../types/ServiceUpdate";

/** Every service, inactive ones included. */
export async function listServices(): Promise<Service[]> {
  return await apiRequest<Service[]>(HttpMethod.Get, "/services");
}

/** Administrators only. */
export async function createService(newService: NewService): Promise<Service> {
  return await apiRequest<Service>(HttpMethod.Post, "/services", newService);
}

/** Administrators only. */
export async function updateService(
  serviceId: number,
  update: ServiceUpdate,
): Promise<Service> {
  return await apiRequest<Service>(
    HttpMethod.Patch,
    `/services/${serviceId}`,
    update,
  );
}
