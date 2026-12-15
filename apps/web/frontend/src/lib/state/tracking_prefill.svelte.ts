/**
 * The email a customer just booked with, set by the booking page so the tracking page can fill it
 * in. Kept in memory only, rather than in the URL, where it would be logged and shared.
 */
export const trackingPrefill = $state({
  email: "",
});
