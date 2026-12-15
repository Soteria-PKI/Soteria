// Appointments (SS-246): dates, text and calendar layout that list, month
// view and week view share. Dates are local "YYYY-MM-DD" text, times "HH:MM".

import type { AppointmentRow } from "./types/AppointmentRow";

const weekday = new Intl.DateTimeFormat("en-US", { weekday: "short" });
const month = new Intl.DateTimeFormat("en-US", {
  month: "long",
  year: "numeric",
});
const range = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  year: "numeric",
});

const pad = (n: number) => String(n).padStart(2, "0");

/** Local midnight of a "YYYY-MM-DD" date. */
export function parseIso(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export const toIso = (date: Date) =>
  `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;

export function addDays(iso: string, days: number): string {
  const date = parseIso(iso);
  date.setDate(date.getDate() + days);
  return toIso(date);
}

/** Sunday of week that holds `iso`. */
export const weekStart = (iso: string) => addDays(iso, -parseIso(iso).getDay());

/** 7 dates, Sunday to Saturday, of week that holds `iso`. */
export const weekDays = (iso: string) =>
  Array.from({ length: 7 }, (_, i) => addDays(weekStart(iso), i));

/** Weeks (Sunday to Saturday) that show month `iso` falls in: 4 to 6 rows. */
export function monthWeeks(iso: string): string[][] {
  const first = `${iso.slice(0, 7)}-01`;
  const next = parseIso(first);
  next.setMonth(next.getMonth() + 1);
  const last = addDays(toIso(next), -1);
  const weeks: string[][] = [];
  for (let day = weekStart(first); day <= last; day = addDays(day, 7)) {
    weeks.push(weekDays(day));
  }
  return weeks;
}

/** "Mon 2026-12-14". */
export const dayLabel = (iso: string) =>
  `${weekday.format(parseIso(iso))} ${iso}`;

/** "December 2026". */
export const monthLabel = (iso: string) => month.format(parseIso(iso));

/** "Dec 13 – 19, 2026" for week that holds `iso`. */
export function weekLabel(iso: string): string {
  const start = weekStart(iso);
  return range.formatRange(parseIso(start), parseIso(addDays(start, 6)));
}

/** Minutes after midnight of "HH:MM". */
export function minutesOf(time: string): number {
  const [h, m] = time.split(":").map(Number);
  return h * 60 + m;
}

/** "HH:MM" of minutes after midnight (wraps after 24 h). */
export const timeText = (minutes: number) =>
  `${pad(Math.floor(minutes / 60) % 24)}:${pad(minutes % 60)}`;

/** "09:00–10:30". */
export const timeRange = (time: string, duration: number) =>
  `${time}–${timeText(minutesOf(time) + duration)}`;

/** "RDV-001006": web number, or id when desktop made it (Q53). */
export const appointmentNumber = (row: AppointmentRow) =>
  `RDV-${String(row.appointment.appointmentNumber ?? row.appointment.id).padStart(6, "0")}`;

/**
 * "Last sync 14:32" today, "Last sync 2026-12-13 14:32" on an older day.
 * `lastSync` is local "YYYY-MM-DD HH:MM", `today` local "YYYY-MM-DD".
 */
export function lastSyncLabel(lastSync: string | null, today: string): string {
  if (!lastSync) return "Not synced yet";
  const [date, time] = lastSync.split(" ");
  return `Last sync ${date === today ? time : lastSync}`;
}

/** Text of sync error Banner; reasons from desktop end with a period. */
export const webErrorText = (reason: string) =>
  `Could not reach the web portal: ${reason.trim().replace(/\.$/, "")}.`;

/** "RDV-001001 · Jean T.": first name and initial of last name. */
export function entryLabel(row: AppointmentRow): string {
  const names = (row.customerName ?? "").trim().split(/\s+/).filter(Boolean);
  const short =
    names.length > 1 ? `${names[0]} ${names[names.length - 1][0]}.` : names[0];
  return short
    ? `${appointmentNumber(row)} · ${short}`
    : `${appointmentNumber(row)}`;
}

/** Email and phone, one per line; empty when none. */
export function contactLines(row: AppointmentRow): string[] {
  const lines: string[] = [];
  for (const value of [row.customerEmail, row.customerPhone]) {
    const text = value?.trim();
    if (text) lines.push(text);
  }
  return lines;
}

/** By date, then by time inside a day. */
export const byDateTime = (a: AppointmentRow, b: AppointmentRow) =>
  a.appointment.dateOccurring.localeCompare(b.appointment.dateOccurring) ||
  a.appointment.timeOccurring.localeCompare(b.appointment.timeOccurring);

/** Place of an entry in week view: column `lane` of `lanes` side by side. */
export type Lane = { lane: number; lanes: number };

/**
 * Lanes for entries of one day, in input order. Entries that overlap (also
 * through a chain of others) share width; each takes first free lane.
 */
export function lanes(spans: { start: number; end: number }[]): Lane[] {
  const order = spans
    .map((span, index) => ({ ...span, index }))
    .sort((a, b) => a.start - b.start || a.end - b.end);
  const result: Lane[] = new Array(spans.length);
  let group: number[] = [];
  let laneEnds: number[] = [];
  let groupEnd = -1;

  const close = () => {
    for (const index of group) result[index].lanes = laneEnds.length;
    group = [];
    laneEnds = [];
  };

  for (const span of order) {
    if (span.start >= groupEnd) close();
    let lane = laneEnds.findIndex((end) => end <= span.start);
    if (lane === -1) lane = laneEnds.length;
    laneEnds[lane] = span.end;
    groupEnd = Math.max(groupEnd, span.end);
    result[span.index] = { lane, lanes: 0 };
    group.push(span.index);
  }
  close();
  return result;
}

/** Appointments page layout: table or calendar grid. */
export type AppointmentsView = "list" | "month" | "week";

const VIEWS: AppointmentsView[] = ["list", "month", "week"];

/**
 * Service order page opened from appointments. `from`, view and date go
 * along, so its back link returns to same view and period.
 */
export const orderHref = (
  orderId: number,
  view: AppointmentsView,
  date: string,
) =>
  `/ServiceOrder/Edit?id=${orderId}&from=appointments&view=${view}&date=${date}`;

/** View and date in an appointments URL; null parts are missing or wrong. */
export function viewFromQuery(params: URLSearchParams): {
  view: AppointmentsView | null;
  date: string | null;
} {
  const date = params.get("date") ?? "";
  return {
    view: VIEWS.find((view) => view === params.get("view")) ?? null,
    date: /^\d{4}-\d{2}-\d{2}$/.test(date) ? date : null,
  };
}

/** Back link of a service order page: appointments view it came from, or list. */
export function orderBackLink(params: URLSearchParams): {
  href: string;
  label: string;
} {
  if (params.get("from") !== "appointments")
    return { href: "/ServiceOrder", label: "Back to service orders" };
  const { view, date } = viewFromQuery(params);
  return {
    href: `/appointments?view=${view ?? "list"}${date ? `&date=${date}` : ""}`,
    label: "Back to appointments",
  };
}
