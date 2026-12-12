const dateTimeFormat = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
});
const timeFormat = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });

/** Formats an ISO date sent by the backend, such as `Dec 11, 2026, 9:30 AM`. */
export function formatDateTime(isoDate: string): string {
  return dateTimeFormat.format(new Date(isoDate));
}

/** Formats an ISO date's time only, such as `10:30 AM`. */
export function formatTime(isoDate: string): string {
  return timeFormat.format(new Date(isoDate));
}

const MINUTES_PER_HOUR = 60;

/** Formats a service's duration, such as `45 min`, `1 h` or `1 h 30 min`. */
export function formatDuration(durationMinutes: number): string {
  const hours = Math.floor(durationMinutes / MINUTES_PER_HOUR);
  const minutes = durationMinutes % MINUTES_PER_HOUR;
  if (hours === 0) {
    return `${minutes} min`;
  }

  if (minutes === 0) {
    return `${hours} h`;
  }

  return `${hours} h ${minutes} min`;
}
