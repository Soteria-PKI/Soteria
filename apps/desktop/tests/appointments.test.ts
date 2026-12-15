// Tests for dates, text and calendar layout of Appointments page (SS-246).
// Run them from apps/desktop with: deno task test
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  appointmentNumber,
  byDateTime,
  contactLines,
  dayLabel,
  entryLabel,
  lanes,
  lastSyncLabel,
  monthLabel,
  monthWeeks,
  orderBackLink,
  orderHref,
  timeRange,
  viewFromQuery,
  weekDays,
  webErrorText,
  weekLabel,
} from "../src/lib/appointments";
import type { AppointmentRow } from "../src/lib/types/AppointmentRow";

const row = (
  dateOccurring: string,
  timeOccurring: string,
  customerName: string | null = "Jean Tremblay",
): AppointmentRow => ({
  appointment: {
    id: 1,
    appointmentNumber: 1001,
    dateTaken: "2026-12-09",
    dateOccurring,
    approved: true,
    serviceId: 6,
    customerId: 1,
    timeOccurring,
    serviceOrderId: 6,
    webAppointmentId: null,
    isNew: false,
  },
  customerName,
  customerEmail: "jean.tremblay@example.com",
  customerPhone: null,
  serviceName: "Brake Pad Replacement",
  versionNumber: 1,
  duration: 90,
});

// Intl puts thin spaces around a range dash; compare with plain spaces.
const plain = (text: string) => text.replace(/\s/g, " ");

test("month grid starts on Sunday and covers whole month", () => {
  const weeks = monthWeeks("2026-12-14");
  assert.equal(weeks.length, 5);
  assert.equal(weeks[0][0], "2026-11-29");
  assert.equal(weeks[4][6], "2027-01-02");
  assert.equal(monthWeeks("2026-02-01").length, 4); // Feb 2026 starts on Sunday
});

test("week runs Sunday to Saturday", () => {
  const days = weekDays("2026-12-16");
  assert.equal(days[0], "2026-12-13");
  assert.equal(days[6], "2026-12-19");
});

test("date text matches Figma", () => {
  assert.equal(dayLabel("2026-12-14"), "Mon 2026-12-14");
  assert.equal(monthLabel("2026-12-14"), "December 2026");
  assert.equal(plain(weekLabel("2026-12-14")), "Dec 13 – 19, 2026");
  assert.equal(plain(weekLabel("2026-12-01")), "Nov 29 – Dec 5, 2026");
  assert.equal(timeRange("09:00", 90), "09:00–10:30");
});

test("entry label and contact lines", () => {
  assert.equal(entryLabel(row("2026-12-14", "09:00")), "RDV-001001 · Jean T.");
  assert.equal(
    entryLabel(row("2026-12-14", "09:00", "Emma")),
    "RDV-001001 · Emma",
  );
  assert.equal(entryLabel(row("2026-12-14", "09:00", null)), "RDV-001001");
  assert.deepEqual(contactLines(row("2026-12-14", "09:00")), [
    "jean.tremblay@example.com",
  ]);
});

test("appointment number is RDV- and 6 digits (Q53)", () => {
  const web = row("2026-12-14", "09:00");
  assert.equal(appointmentNumber(web), "RDV-001001");
  const local = {
    ...web,
    appointment: { ...web.appointment, id: 42, appointmentNumber: null },
  };
  assert.equal(appointmentNumber(local), "RDV-000042");
});

test("last sync text shows time today, date and time before", () => {
  assert.equal(lastSyncLabel(null, "2026-12-14"), "Not synced yet");
  assert.equal(
    lastSyncLabel("2026-12-14 14:32", "2026-12-14"),
    "Last sync 14:32",
  );
  assert.equal(
    lastSyncLabel("2026-12-13 09:05", "2026-12-14"),
    "Last sync 2026-12-13 09:05",
  );
});

test("sync error text has one end period", () => {
  assert.equal(
    webErrorText("The web portal refused the key."),
    "Could not reach the web portal: The web portal refused the key.",
  );
  assert.equal(
    webErrorText("connection refused"),
    "Could not reach the web portal: connection refused.",
  );
});

test("sort by date, then time", () => {
  const rows = [
    row("2026-12-15", "08:00"),
    row("2026-12-14", "14:00"),
    row("2026-12-14", "09:00"),
  ].sort(byDateTime);
  assert.deepEqual(
    rows.map(
      (r) => `${r.appointment.dateOccurring} ${r.appointment.timeOccurring}`,
    ),
    ["2026-12-14 09:00", "2026-12-14 14:00", "2026-12-15 08:00"],
  );
});

test("overlapping entries share width, others take full width", () => {
  // 9:00–10:30 and 10:00–11:00 overlap; 11:00–12:00 is alone.
  assert.deepEqual(
    lanes([
      { start: 540, end: 630 },
      { start: 600, end: 660 },
      { start: 660, end: 720 },
    ]),
    [
      { lane: 0, lanes: 2 },
      { lane: 1, lanes: 2 },
      { lane: 0, lanes: 1 },
    ],
  );
});

test("service order opened from a calendar goes back to that view", () => {
  const href = orderHref(7, "week", "2026-12-14");
  assert.equal(
    href,
    "/ServiceOrder/Edit?id=7&from=appointments&view=week&date=2026-12-14",
  );
  const params = new URL(href, "http://app").searchParams;
  assert.deepEqual(orderBackLink(params), {
    href: "/appointments?view=week&date=2026-12-14",
    label: "Back to appointments",
  });
  assert.deepEqual(viewFromQuery(params), {
    view: "week",
    date: "2026-12-14",
  });
});

test("service order without origin goes back to service orders", () => {
  assert.deepEqual(orderBackLink(new URLSearchParams("id=7")), {
    href: "/ServiceOrder",
    label: "Back to service orders",
  });
});

test("wrong view or date in URL is ignored", () => {
  const params = new URLSearchParams(
    "from=appointments&view=year&date=14-12-2026",
  );
  assert.deepEqual(viewFromQuery(params), { view: null, date: null });
  assert.equal(orderBackLink(params).href, "/appointments?view=list");
});
