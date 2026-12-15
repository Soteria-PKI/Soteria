// Services (SS-245): text and totals that list page and service page share.
// Rust sends calculated values on load; totals here only follow edits while
// user types, before a save.

import type { Assembly } from "./types/Assembly";
import type { CompleteAssembly } from "./types/CompleteAssembly";
import type { CompleteService } from "./types/CompleteService";
import type { Item } from "./types/Item";
import type { Labour } from "./types/Labour";

/** Ids of `service_status` rows (created by schema). */
export const SERVICE_STATUS = {
  draft: 1,
  published: 2,
  archived: 3,
} as const;

/** What a status cell shows. "unpublished" is a published service with changes. */
export type ServiceState = "draft" | "published" | "unpublished" | "archived";

export type LineKind = "labour" | "item" | "assembly";

/** One editable line. `quantity` is null while its input is empty. */
export type EditLine = {
  kind: LineKind;
  id: number;
  name: string;
  sku: string | null;
  unitPrice: number;
  /** Minutes for one unit; 0 for items and assemblies. */
  duration: number;
  quantity: number | null;
  /** Record is archived (SS-264): line shows "Archived". */
  archived?: boolean;
};

const money = new Intl.NumberFormat("en-CA", {
  style: "currency",
  currency: "CAD",
});
const durationText = new Intl.DurationFormat("en", { style: "narrow" });

export const formatMoney = (amount: number) => money.format(amount);

/** "45m", "1h", "1h 30m". */
export function formatDuration(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return durationText.format({ minutes: rest });
  return durationText.format(rest === 0 ? { hours } : { hours, minutes: rest });
}

export function serviceState(complete: CompleteService): ServiceState {
  switch (complete.service.statusId) {
    case SERVICE_STATUS.draft:
      return "draft";
    case SERVICE_STATUS.archived:
      return "archived";
    default:
      return complete.hasUnpublishedChanges ? "unpublished" : "published";
  }
}

export const lineTotal = (line: EditLine) =>
  line.unitPrice * (line.quantity ?? 0);

/** Subtotals by kind, calculated price, and duration of edited lines. */
export function totals(lines: EditLine[]) {
  const sum = (kind: LineKind) =>
    lines.filter((l) => l.kind === kind).reduce((s, l) => s + lineTotal(l), 0);
  const labour = sum("labour");
  const item = sum("item");
  const assembly = sum("assembly");
  return {
    labour,
    item,
    assembly,
    calculated: labour + item + assembly,
    duration: lines.reduce((s, l) => s + l.duration * (l.quantity ?? 0), 0),
  };
}

/** Price that web side gets after publish: manual price, or else calculated. */
export const finalPrice = (manual: number | null, calculated: number) =>
  manual ?? calculated;

/** A labour, item or assembly that a line can show, without its quantity. */
export type LineSource = Omit<EditLine, "quantity">;

/** Empty price counts as 0, as in Rust totals. */
export const labourSource = (labour: Labour): LineSource => ({
  kind: "labour",
  id: labour.id,
  name: labour.name,
  sku: labour.sku,
  unitPrice: labour.price ?? 0,
  duration: labour.duration ?? 0,
  archived: labour.archived ?? false,
});

export const itemSource = (item: Item): LineSource => ({
  kind: "item",
  id: item.id,
  name: item.name,
  sku: item.sku,
  unitPrice: item.price ?? 0,
  duration: 0,
  archived: item.archived ?? false,
});

/** `assembly.price` is a manual price only: services use effective price. */
export const assemblySource = (
  assembly: Assembly,
  effectivePrice: number,
): LineSource => ({
  kind: "assembly",
  id: assembly.id,
  name: assembly.name,
  sku: assembly.sku,
  unitPrice: effectivePrice,
  duration: 0,
  archived: assembly.archived ?? false,
});

/** What line picker offers, in table order: labour, items, assemblies. */
export const lineSources = (
  labours: Labour[],
  items: Item[],
  assemblies: CompleteAssembly[],
): LineSource[] => [
  ...labours.map(labourSource),
  ...items.map(itemSource),
  ...assemblies.map((c) => assemblySource(c.assembly, c.effectivePrice)),
];

/** Lines of a service as stored, in table order: labour, items, assemblies. */
export function toEditLines(complete: CompleteService): EditLine[] {
  return [
    ...complete.labours.map(({ labour, quantity }) => ({
      ...labourSource(labour),
      quantity,
    })),
    ...complete.items.map(({ item, quantity }) => ({
      ...itemSource(item),
      quantity,
    })),
    ...complete.assemblies.map(({ assembly, quantity, effectivePrice }) => ({
      ...assemblySource(assembly, effectivePrice),
      quantity,
    })),
  ];
}
