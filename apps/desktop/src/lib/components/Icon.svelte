<script module lang="ts">
  export type IconName =
    | "chevron-down"
    | "chevron-up"
    | "chevron-left"
    | "chevron-right"
    | "chevrons-left"
    | "chevrons-right"
    | "close"
    | "arrow-left"
    | "arrow-right"
    | "sort"
    | "sort-asc"
    | "sort-desc"
    | "search"
    | "log-out"
    | "check"
    | "dot"
    | "logo"
    | "plus"
    | "calendar"
    | "list"
    | "more"
    | "alert"
    | "check-circle"
    | "info"
    | "home"
    | "inventory"
    | "incoming"
    | "purchase-order"
    | "service-order"
    | "services"
    | "appointments";

  export type IconSize = "xs" | "sm" | "md" | "xl";

  function circle(cx: number, cy: number, r: number): string {
    return `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`;
  }

  function rect(x: number, y: number, w: number, h: number, r: number): string {
    return (
      `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}` +
      `a${r} ${r} 0 0 1 ${-r} ${r}h${-(w - 2 * r)}a${r} ${r} 0 0 1 ${-r} ${-r}` +
      `v${-(h - 2 * r)}a${r} ${r} 0 0 1 ${r} ${-r}z`
    );
  }

  // Lucide shapes on a 24 grid (design system Icon set, D25, D38, D39).
  const PATHS: Record<IconName, string[]> = {
    "chevron-down": ["m6 9 6 6 6-6"],
    "chevron-up": ["m18 15-6-6-6 6"],
    "chevron-left": ["m15 18-6-6 6-6"],
    "chevron-right": ["m9 18 6-6-6-6"],
    "chevrons-left": ["m11 17-5-5 5-5", "m18 17-5-5 5-5"],
    "chevrons-right": ["m6 17 5-5-5-5", "m13 17 5-5-5-5"],
    close: ["M18 6 6 18", "m6 6 12 12"],
    "arrow-left": ["m12 19-7-7 7-7", "M19 12H5"],
    "arrow-right": ["M5 12h14", "m12 5 7 7-7 7"],
    sort: ["m7 15 5 5 5-5", "m7 9 5-5 5 5"],
    "sort-asc": ["m5 12 7-7 7 7", "M12 19V5"],
    "sort-desc": ["M12 5v14", "m19 12-7 7-7-7"],
    search: [circle(11, 11, 8), "m21 21-4.3-4.3"],
    "log-out": [
      "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4",
      "m16 17 5-5-5-5",
      "M21 12H9",
    ],
    check: ["M20 6 9 17l-5-5"],
    dot: [circle(12, 12, 4)],
    logo: [
      rect(3, 3, 7, 7, 1),
      rect(14, 3, 7, 7, 1),
      rect(14, 14, 7, 7, 1),
      rect(3, 14, 7, 7, 1),
    ],
    plus: ["M5 12h14", "M12 5v14"],
    calendar: ["M8 2v4", "M16 2v4", rect(3, 4, 18, 18, 2), "M3 10h18"],
    list: ["M3 6h.01", "M3 12h.01", "M3 18h.01", "M8 6h13", "M8 12h13", "M8 18h13"],
    more: [circle(5, 12, 1), circle(12, 12, 1), circle(19, 12, 1)],
    alert: [circle(12, 12, 10), "M12 8v4", "M12 16h.01"],
    "check-circle": [circle(12, 12, 10), "m9 12 2 2 4-4"],
    info: [circle(12, 12, 10), "M12 16v-4", "M12 8h.01"],
    home: [
      "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8",
      "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    ],
    inventory: [
      "M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z",
      "M12 22V12",
      "m3.3 7 7.703 4.734a2 2 0 0 0 1.994 0L20.7 7",
      "m7.5 4.27 9 5.15",
    ],
    incoming: [
      "M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2",
      "M15 18H9",
      "M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14",
      circle(17, 18, 2),
      circle(7, 18, 2),
    ],
    "purchase-order": [
      rect(8, 2, 8, 4, 1),
      "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2",
      "M12 11h4",
      "M12 16h4",
      "M8 11h.01",
      "M8 16h.01",
    ],
    "service-order": [
      "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z",
    ],
    services: [
      "M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z",
      circle(7.5, 7.5, 0.5),
    ],
    appointments: [
      "M21 7.5V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h3.5",
      "M16 2v4",
      "M8 2v4",
      "M3 10h5",
      "M17.5 17.5 16 16.3V14",
      circle(16, 16, 6),
    ],
  };
</script>

<script lang="ts">
  // One icon of design system set (D25). Color follows text (currentColor).
  // Without a label, icon is decoration and screen readers skip it.
  let {
    name,
    size = "md",
    label,
  }: {
    name: IconName;
    size?: IconSize;
    label?: string;
  } = $props();
</script>

<svg
  class={["icon", `icon-${size}`]}
  viewBox="0 0 24 24"
  fill={name === "dot" ? "currentColor" : "none"}
  stroke={name === "dot" ? "none" : "currentColor"}
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
>
  {#each PATHS[name] as d, i (i)}
    <path {d} />
  {/each}
</svg>

<style>
  .icon {
    display: inline-block;
    flex-shrink: 0;
    vertical-align: middle;
  }
  .icon-xs {
    width: var(--icon-size-xs);
    height: var(--icon-size-xs);
  }
  .icon-sm {
    width: var(--icon-size-sm);
    height: var(--icon-size-sm);
  }
  .icon-md {
    width: var(--icon-size-md);
    height: var(--icon-size-md);
  }
  .icon-xl {
    width: var(--icon-size-xl);
    height: var(--icon-size-xl);
  }
</style>
