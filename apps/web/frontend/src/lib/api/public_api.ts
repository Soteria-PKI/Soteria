import { apiRequest, HttpMethod } from "./api_client";
import type { AppointmentLookup } from "../types/AppointmentLookup";
import type { AppointmentRequest } from "../types/AppointmentRequest";
import type { AppointmentRequestResult } from "../types/AppointmentRequestResult";
import type { BusySlot } from "../types/BusySlot";
import type { Service } from "../types/Service";

/** The services customers can book, by name. */
export async function listBookableServices(): Promise<Service[]> {
  return await apiRequest<Service[]>(HttpMethod.Get, "/public/services");
}

/**
 * The times taken by approved appointments for the service between `from` and `to` (ISO dates, at
 * most 7 days apart).
 */
export async function listBusySlots(
  serviceId: number,
  from: string,
  to: string,
): Promise<BusySlot[]> {
  const query = new URLSearchParams({ from, to });

  return await apiRequest<BusySlot[]>(
    HttpMethod.Get,
    `/public/services/${serviceId}/busy?${query}`,
  );
}

/** Sends the customer's request; it stays pending until staff decide on it. */
export async function requestAppointment(
  request: AppointmentRequest,
): Promise<AppointmentRequestResult> {
  return await apiRequest<AppointmentRequestResult>(
    HttpMethod.Post,
    "/public/appointments",
    request,
  );
}

/** Finds the customer's appointment from its number and the email it was requested with. */
export async function lookUpAppointment(
  lookup: AppointmentLookup,
): Promise<AppointmentRequestResult> {
  return await apiRequest<AppointmentRequestResult>(
    HttpMethod.Post,
    "/public/appointments/lookup",
    lookup,
  );
}

export async function cancelAppointment(
  lookup: AppointmentLookup,
): Promise<AppointmentRequestResult> {
  return await apiRequest<AppointmentRequestResult>(
    HttpMethod.Post,
    "/public/appointments/cancel",
    lookup,
  );
}
