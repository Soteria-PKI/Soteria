import type { BusySlot } from "../types/BusySlot";

const MILLISECONDS_PER_MINUTE = 60 * 1000;

/** The start and end of a day in the customer's time zone, as ISO dates for the API. */
export interface DayBounds {
  from: string;
  to: string;
}

/** Today's date in the customer's time zone, as `YYYY-MM-DD` for a date field. */
export function todayDate(): string {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");

  return `${now.getFullYear()}-${month}-${day}`;
}

/** The day `date` (`YYYY-MM-DD`) spans in the customer's time zone. */
export function dayBounds(date: string): DayBounds {
  const start = new Date(`${date}T00:00`);
  const end = new Date(start);
  end.setDate(start.getDate() + 1);

  return { from: start.toISOString(), to: end.toISOString() };
}

/**
 * The moment the customer picked, from a date (`YYYY-MM-DD`) and a time (`HH:MM`) in their time
 * zone, or `null` while either is missing.
 */
export function pickedMoment(date: string, time: string): Date | null {
  if (date === "" || time === "") return null;

  const moment = new Date(`${date}T${time}`);
  if (Number.isNaN(moment.getTime())) return null;

  return moment;
}

/**
 * Whether an appointment starting at `startsAt` for `durationMinutes` shares time with a busy
 * slot. Slots that only touch don't overlap, as in the backend's `TimeSlot::overlaps`.
 */
export function isSlotTaken(
  startsAt: Date,
  durationMinutes: number,
  busySlots: BusySlot[],
): boolean {
  const start = startsAt.getTime();
  const end = start + durationMinutes * MILLISECONDS_PER_MINUTE;

  return busySlots.some((busySlot) => {
    const busyStart = new Date(busySlot.startsAt).getTime();
    const busyEnd = new Date(busySlot.endsAt).getTime();

    return start < busyEnd && busyStart < end;
  });
}
