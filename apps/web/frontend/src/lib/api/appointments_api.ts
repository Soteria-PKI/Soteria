import { AppointmentStatus } from "../enums/AppointmentStatus";
import { apiRequest, HttpMethod } from "./api_client";
import type { Appointment } from "../types/Appointment";
import type { AppointmentRejection } from "../types/AppointmentRejection";

/** Lists the appointments by date, only those with `status` when given. */
export async function listAppointments(
  status: `${AppointmentStatus}` | null,
): Promise<Appointment[]> {
  let query = "";
  if (status !== null) {
    query = `?status=${status}`;
  }

  return await apiRequest<Appointment[]>(
    HttpMethod.Get,
    `/appointments${query}`,
  );
}

export async function approveAppointment(
  appointmentId: number,
): Promise<Appointment> {
  return await apiRequest<Appointment>(
    HttpMethod.Post,
    `/appointments/${appointmentId}/approve`,
  );
}

export async function rejectAppointment(
  appointmentId: number,
  rejection: AppointmentRejection,
): Promise<Appointment> {
  return await apiRequest<Appointment>(
    HttpMethod.Post,
    `/appointments/${appointmentId}/reject`,
    rejection,
  );
}
