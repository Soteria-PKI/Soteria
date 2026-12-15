import { AppointmentStatus } from "../enums/AppointmentStatus";
import { StaffRole } from "../enums/StaffRole";

/** The label shown for an appointment's status, such as `Pending`. */
export function appointmentStatusLabel(status: `${AppointmentStatus}`): string {
  let label = "";
  switch (status) {
    case AppointmentStatus.Pending:
      label = "Pending";
      break;
    case AppointmentStatus.Approved:
      label = "Approved";
      break;
    case AppointmentStatus.Rejected:
      label = "Rejected";
      break;
    case AppointmentStatus.Cancelled:
      label = "Cancelled";
      break;
  }

  return label;
}

/** The label shown for a staff member's role, such as `Administrator`. */
export function staffRoleLabel(role: `${StaffRole}`): string {
  let label = "";
  switch (role) {
    case StaffRole.Internal:
      label = "Internal user";
      break;
    case StaffRole.Administrator:
      label = "Administrator";
      break;
  }

  return label;
}
