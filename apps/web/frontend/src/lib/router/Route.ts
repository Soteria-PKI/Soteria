/** The portal's pages, by path. Followed with [`router`](./router.svelte.ts). */
export enum Route {
  /** Customers book an appointment. The page for any unknown path. */
  Booking = "/",
  /** Customers follow up on, or cancel, an appointment. */
  Tracking = "/track",
  /** Staff review appointment requests, after logging in. */
  Appointments = "/staff",
  /** Administrators only. */
  Staff = "/staff/accounts",
  /** Administrators only. */
  Services = "/staff/services",
}

/** The pages customers see without logging in. */
export const CUSTOMER_ROUTES: Route[] = [Route.Booking, Route.Tracking];
