<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import {
    STATUS_FINISHED,
    STATUS_WAITING,
    loadSoStatuses,
    neededStock,
    statusName,
    statusVariantOf,
    takesStock,
  } from "$lib/serviceOrderStatus";
  import { orderBackLink } from "$lib/appointments";
  import {
    kitPartsOf,
    lineNeedsReorder,
    neededForOrdersKeys,
  } from "$lib/reorderList";
  import Banner from "$lib/components/Banner.svelte";
  import Dialog from "$lib/components/Dialog.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import NewItemDialog, {
    type CreatedRecord,
  } from "$lib/components/NewItemDialog.svelte";
  import OrderPrint, { type PrintRow } from "$lib/components/OrderPrint.svelte";
  import OrderTotalsCard from "$lib/components/OrderTotalsCard.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import Select, { type SelectOption } from "$lib/components/Select.svelte";
  import ShopDetailsDialog from "$lib/components/ShopDetailsDialog.svelte";
  import { formatMoney } from "$lib/services";
  import {
    discountText,
    lineDiscount,
    lineMargin,
    lineTotal,
    moneyText,
    priceChanged,
    priceValid,
    unitPriceInput,
  } from "$lib/serviceOrderPrices";
  import type { ServiceOrder } from "$lib/types/ServiceOrder";
  import type { CompleteServiceOrder } from "$lib/types/CompleteServiceOrder";
  import type { CompleteServiceOrderInput } from "$lib/types/CompleteServiceOrderInput";
  import type { ServiceOrderSaveResult } from "$lib/types/ServiceOrderSaveResult";
  import type { SoStatus } from "$lib/types/SoStatus";
  import type { Item } from "$lib/types/Item";
  import type { Labour } from "$lib/types/Labour";
  import type { Assembly } from "$lib/types/Assembly";
  import type { LinePrice } from "$lib/types/LinePrice";
  import type { ServicePart } from "$lib/types/ServicePart";
  import type { PartKind } from "$lib/types/PartKind";
  import type { OrderTotals } from "$lib/types/OrderTotals";
  import type { ShopSettings } from "$lib/types/ShopSettings";
  import type { Appointment } from "$lib/types/Appointment";
  import type { Employee } from "$lib/types/Employee";
  import type { Customer } from "$lib/types/Customer";
  import type { StockCheck } from "$lib/types/StockCheck";
  import type { ServicePartStock } from "$lib/types/ServicePartStock";
  import type { StockKind } from "$lib/types/StockKind";
  import type { ReorderRow } from "$lib/types/ReorderRow";
  import type { JuncAssemblyItem } from "$lib/types/JuncAssemblyItem";

  // /ServiceOrder/Edit?id=<id> edits an existing order;
  // /ServiceOrder/Edit (no id) creates a new one.

  // One item, labour or assembly on the order. `name` and `sku` are only
  // for display.
  type LineKind = PartKind;
  type Line = {
    kind: LineKind;
    id: number;
    name: string;
    sku: string | null;
    /** Record is archived (SS-264): line shows "Archived" and keeps working. */
    archived: boolean;
    quantity: number | null; // also null while the quantity input is empty
    /** Frozen values; null on a new line until totals give current ones. */
    price: LinePrice | null;
    /** Unit price input; null while it is empty. */
    unitPrice: number | null;
  };

  // One service version on order (SS-266), with its read-only parts.
  type ServiceLine = {
    versionId: number;
    name: string;
    versionNumber: number | null;
    quantity: number | null;
    price: LinePrice;
    unitPrice: number | null;
    parts: ServicePart[];
  };

  /** Kind of an order line or of a service part. */
  const KIND_LABEL: Record<LineKind, string> = {
    item: "Item",
    labour: "Labour",
    assembly: "Assembly",
  };
  const GROUP_LABEL: Record<LineKind, string> = {
    item: "Items",
    labour: "Labour",
    assembly: "Assemblies",
  };
  const KINDS: LineKind[] = ["item", "labour", "assembly"];

  // Editable copy of the order: the fields on the Figma create/edit screen
  // plus the status. Dates and notes are "" while empty so they can bind to
  // inputs.
  type Draft = {
    dateCreated: string;
    dateDue: string;
    employeeId: number | null;
    customerId: number | null;
    notesInternal: string;
    notesReceipt: string;
    statusId: number;
    services: ServiceLine[];
    lines: Line[];
  };

  const today = () => new Date().toISOString().slice(0, 10);
  const errorText = (e: unknown) =>
    e instanceof Error ? e.message : String(e);

  const blankOrder = (): CompleteServiceOrder => ({
    serviceOrder: {
      id: 0,
      dateCreated: today(),
      dateDue: null,
      employeeId: null,
      customerId: null,
      notesReceipt: null,
      notesInternal: null,
      statusId: STATUS_WAITING,
    },
    items: [],
    labours: [],
    assemblies: [],
    services: [],
    isNew: false,
  });

  // Items, then labour, then assemblies, each sorted by name by the backend.
  const toLines = (c: CompleteServiceOrder): Line[] => [
    ...c.items.map(({ item, quantity, price }) => ({
      kind: "item" as const,
      id: item.id,
      name: item.name,
      sku: item.sku,
      archived: item.archived ?? false,
      quantity,
      price,
      unitPrice: price.unitPrice,
    })),
    ...c.labours.map(({ labour, quantity, price }) => ({
      kind: "labour" as const,
      id: labour.id,
      name: labour.name,
      sku: labour.sku,
      archived: labour.archived ?? false,
      quantity,
      price,
      unitPrice: price.unitPrice,
    })),
    ...c.assemblies.map(({ assembly, quantity, price }) => ({
      kind: "assembly" as const,
      id: assembly.id,
      name: assembly.name,
      sku: assembly.sku,
      archived: assembly.archived ?? false,
      quantity,
      price,
      unitPrice: price.unitPrice,
    })),
  ];

  const toServices = (c: CompleteServiceOrder): ServiceLine[] =>
    (c.services ?? []).map(({ service, quantity, price, parts }) => ({
      versionId: service.id,
      name: service.name,
      versionNumber: service.versionNumber,
      quantity,
      price,
      unitPrice: price.unitPrice,
      parts,
    }));

  const toDraft = (c: CompleteServiceOrder): Draft => ({
    dateCreated: c.serviceOrder.dateCreated ?? "",
    dateDue: c.serviceOrder.dateDue ?? "",
    employeeId: c.serviceOrder.employeeId,
    customerId: c.serviceOrder.customerId,
    notesInternal: c.serviceOrder.notesInternal ?? "",
    notesReceipt: c.serviceOrder.notesReceipt ?? "",
    statusId: c.serviceOrder.statusId,
    services: toServices(c),
    lines: toLines(c),
  });

  // Quantity that save, totals and print use. An empty input keeps Save and
  // Print off, so 1 only lets totals load while user types.
  const inputQuantity = (l: Line | ServiceLine) => l.quantity ?? 1;

  // Body of create_complete_service_order / update_complete_service_order.
  const toInput = (id: number, d: Draft): CompleteServiceOrderInput => {
    const linesOf = (kind: LineKind) =>
      d.lines
        .filter((l) => l.kind === kind)
        .map((l) => ({
          id: l.id,
          quantity: inputQuantity(l),
          unitPrice: unitPriceInput(l),
        }));
    const serviceOrder: ServiceOrder = {
      id,
      dateCreated: d.dateCreated,
      dateDue: d.dateDue.trim() || null,
      employeeId: d.employeeId,
      customerId: d.customerId,
      notesInternal: d.notesInternal.trim() || null,
      notesReceipt: d.notesReceipt.trim() || null,
      statusId: d.statusId,
    };
    return {
      serviceOrder,
      items: linesOf("item"),
      labours: linesOf("labour"),
      assemblies: linesOf("assembly"),
      services: d.services.map((s) => ({
        id: s.versionId,
        quantity: inputQuantity(s),
        unitPrice: unitPriceInput(s),
      })),
    };
  };

  let complete = $state<CompleteServiceOrder | null>(null);
  const order = $derived(complete?.serviceOrder ?? null);
  let draft = $state<Draft | null>(null);
  let statuses = $state<SoStatus[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let saving = $state(false);
  let saveError = $state<string | null>(null);

  let items = $state<Item[]>([]);
  let labours = $state<Labour[]>([]);
  let assemblies = $state<Assembly[]>([]);
  let employees = $state<Employee[]>([]);
  let customers = $state<Customer[]>([]);

  const idParam = $derived(page.url.searchParams.get("id"));
  const isNew = $derived(idParam === null);
  // Opened from appointments: back link returns to that view and period.
  const back = $derived(orderBackLink(page.url.searchParams));

  // Status of the saved order (not the one picked in the form). A finished
  // order is read-only.
  const savedStatus = $derived(statusName(statuses, order?.statusId));
  const variant = $derived(statusVariantOf(order?.statusId));
  const locked = $derived(!isNew && order?.statusId === STATUS_FINISHED);

  // Guards against a slow earlier response overwriting a newer one.
  let loadToken = 0;

  async function load(id: number) {
    const token = ++loadToken;
    dropChecks();
    loading = true;
    error = null;
    try {
      if (!Number.isInteger(id)) throw new Error("Invalid service order id");
      const found = await invoke<CompleteServiceOrder | null>(
        "read_one_complete_service_order",
        { id },
      );
      if (!found) throw new Error(`Service order ${id} not found`);
      if (token !== loadToken) return;
      complete = found;
      draft = toDraft(found);
      resetDates();

      if (found.isNew) {
        markSeen(id);
      }
    } catch (e) {
      if (token !== loadToken) return;
      complete = draft = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  // Opening an order clears "New" of its appointment (SS-279). Not awaited: a
  // failure only keeps "New" shown in lists.
  async function markSeen(id: number) {
    try {
      await invoke("mark_service_order_seen", { id });
    } catch (e) {
      console.error(e);
    }
  }

  function initNew() {
    ++loadToken; // drop any in-flight load
    dropChecks();
    complete = blankOrder();
    draft = toDraft(complete);
    resetDates();
    error = null;
    loading = false;
  }

  // "Reorder" on a line follows "Needed for SO's" rows of reorder list
  // (SS-260), so it matches that list and banner of service order list.
  let reorderRows = $state<ReorderRow[]>([]);
  let kitLinks = $state<JuncAssemblyItem[]>([]);
  const neededKeys = $derived(neededForOrdersKeys(reorderRows));
  const kitParts = $derived(kitPartsOf(kitLinks));
  let reorderToken = 0;

  async function loadReorder() {
    const token = ++reorderToken;
    try {
      const [rows, links] = await Promise.all([
        invoke<ReorderRow[]>("read_reorder_list"),
        invoke<JuncAssemblyItem[]>("read_junc_assembly_item"),
      ]);
      if (token !== reorderToken) return;
      reorderRows = rows;
      kitLinks = links;
    } catch (e) {
      console.error(e);
    }
  }

  // Re-runs only when the ?id changes. The body is untracked so the state it
  // writes can't re-trigger it and reset the form while the user is typing.
  $effect(() => {
    const id = idParam;
    untrack(() => {
      saveError = null;
      createdName = null;
      loadReorder();
      if (id === null) initNew();
      else load(Number(id));
    });
  });

  // Dropdown options.
  onMount(() => {
    Promise.all([
      invoke<Item[]>("read_active_item"),
      invoke<Labour[]>("read_active_labour"),
      invoke<Assembly[]>("read_active_assembly"),
      invoke<Employee[]>("read_employee"),
      invoke<Customer[]>("read_customer"),
      loadSoStatuses(),
    ])
      .then(([i, l, a, e, c, s]) => {
        items = i;
        labours = l;
        assemblies = a;
        employees = e;
        customers = c;
        statuses = s;
      })
      .catch((e) => (saveError = String(e)));
  });

  const statusOptions = $derived<SelectOption[]>(
    statuses.map((s) => ({ value: s.id, label: s.name })),
  );
  const employeeOptions = $derived<SelectOption[]>([
    { value: null, label: "—" },
    ...employees.map((e) => ({
      value: e.id,
      label: `${e.name} (${e.employeeNumber})`,
    })),
  ]);
  const customerOptions = $derived<SelectOption[]>([
    { value: null, label: "—" },
    ...customers.map((c) => ({ value: c.id, label: c.name })),
  ]);

  const quantityValid = (q: number | null) =>
    q !== null && Number.isInteger(q) && q >= 1;
  // Empty price of a new line without values yet: Rust uses current price.
  const unitPriceValid = (l: Line | ServiceLine) =>
    (l.price === null && l.unitPrice === null) || priceValid(l.unitPrice);
  const lineValid = (l: Line | ServiceLine) =>
    quantityValid(l.quantity) && unitPriceValid(l);

  // A date input holding something that isn't a real date (like 06-31) or is
  // out of range reports its value as "", the same as an empty field. So the
  // draft alone can't tell "cleared" from "invalid": ask the input itself.
  type DateField = "dateCreated" | "dateDue";
  let badDates = $state<Record<DateField, boolean>>({
    dateCreated: false,
    dateDue: false,
  });
  const checkDate = (field: DateField) => (e: Event) => {
    badDates[field] = !(e.currentTarget as HTMLInputElement).validity.valid;
  };
  const resetDates = () => {
    badDates = { dateCreated: false, dateDue: false };
  };
  const MAX_DATE = "9999-12-31";

  // An invalid date counts as a change, so Cancel has something to discard
  // while Save stays disabled.
  const dirty = $derived(
    !!complete &&
      !!draft &&
      (badDates.dateCreated ||
        badDates.dateDue ||
        JSON.stringify(draft) !== JSON.stringify(toDraft(complete))),
  );
  // date_created is the only NOT NULL column.
  const valid = $derived(
    !!draft &&
      draft.dateCreated.trim() !== "" &&
      !badDates.dateCreated &&
      !badDates.dateDue &&
      draft.lines.every(lineValid) &&
      draft.services.every(lineValid),
  );

  // ---- Totals (SS-266) ----------------------------------------------------

  // Rust computes totals of draft as it would save it (taxes per tax class).
  let totals = $state<OrderTotals | null>(null);
  let totalsToken = 0;
  const totalsInput = $derived(
    order && draft ? JSON.stringify(toInput(order.id, draft)) : null,
  );
  /** Draft input of newest answer that counted. */
  let totalsFor = $state<string | null>(null);
  /** Newest call failed; stays until a call works, old totals stay hidden. */
  let totalsError = $state<string | null>(null);
  // Before totals of current draft are back, a new line has no price and
  // would print 0.
  const totalsReady = $derived(
    totalsInput !== null && totalsFor === totalsInput,
  );

  // Each draft change asks again; only answer to newest call counts.
  $effect(() => {
    const input = totalsInput;
    if (input === null) return;
    const token = ++totalsToken;
    invoke<OrderTotals>("read_service_order_totals", {
      order: JSON.parse(input),
    })
      .then((next) => {
        if (token !== totalsToken) return;
        totals = next;
        totalsFor = input;
        totalsError = null;
        fillNewLines(next);
      })
      .catch((e) => {
        if (token !== totalsToken) return;
        totalsError = errorText(e);
      });
  });

  /** Values of each line from Rust, by "<table>:<target id>". */
  const resolved = $derived(
    new Map(
      (totals?.lines ?? []).map((l) => [`${l.table}:${l.targetId}`, l.price]),
    ),
  );

  /**
   * Values a line shows: from Rust once totals of current draft are back,
   * before that frozen ones with typed price. Null ("—"): a bad input, or a
   * new line whose current values are not back yet.
   */
  const shownPrice = (line: Line | ServiceLine): LinePrice | null => {
    if (!lineValid(line)) return null;
    if (totalsReady) {
      const key =
        "versionId" in line
          ? `service:${line.versionId}`
          : lineKey(line.kind, line.id);
      return resolved.get(key) ?? line.price;
    }
    return (
      line.price && {
        ...line.price,
        unitPrice: line.unitPrice ?? line.price.unitPrice,
      }
    );
  };

  // A new line keeps its current values as frozen ones, so its input shows
  // that price. A price typed before answer stays a hand price.
  function fillNewLines(next: OrderTotals) {
    for (const line of draft?.lines ?? []) {
      if (line.price !== null || line.unitPrice !== null) continue;
      const price = next.lines.find(
        (l) => l.table === line.kind && l.targetId === line.id,
      )?.price;
      if (price) {
        line.price = price;
        line.unitPrice = price.unitPrice;
      }
    }
  }

  // ---- Order tools (SS-266) -----------------------------------------------

  // "Show cost" is a view setting, not saved: app has no roles yet (Q39).
  let showCost = $state(false);
  /** Name and Changed, Qty, Unit price, Discount, [cost, margin], Total, [action] */
  const columnCount = $derived((locked ? 6 : 7) + (showCost ? 2 : 0));
  let resetting = $state(false);
  // Rust refuses a reset outside "En attente"; it works on saved order only.
  const canReset = $derived(!isNew && order?.statusId === STATUS_WAITING);

  async function resetPrices() {
    if (!order || dirty || resetting || saving || stockBusy) return;
    const id = order.id;
    resetting = true;
    saveError = null;
    try {
      await invoke("reset_service_order_prices", { id });
      await load(id);
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      resetting = false;
    }
  }

  // ---- Order from an appointment (SS-266, Q41) ------------------------------

  let appointments = $state<Appointment[]>([]);
  let appointmentsError = $state<string | null>(null);
  onMount(() => {
    invoke<Appointment[]>("read_appointment")
      .then((a) => (appointments = a))
      .catch((e) => (appointmentsError = errorText(e)));
  });

  // Appointment with a service made this order, but no published version
  // gave it a service line: order has no lines at all.
  const noPublishedVersion = $derived(
    !isNew &&
      !!complete &&
      appointments.some(
        (a) =>
          a.serviceOrderId === complete?.serviceOrder.id && a.serviceId !== null,
      ) &&
      complete.items.length +
        complete.labours.length +
        complete.assemblies.length +
        (complete.services?.length ?? 0) ===
        0,
  );

  // ---- Print quote and invoice (SS-266, Q40) --------------------------------

  // Empty shop settings print no name and no address. Null while they load
  // or after a failed read: Print stays off, so no quote prints without its
  // header.
  let shop = $state<ShopSettings | null>(null);
  let shopError = $state<string | null>(null);
  onMount(() => {
    invoke<ShopSettings>("read_shop_settings")
      .then((s) => (shop = s))
      .catch((e) => (shopError = errorText(e)));
  });
  let shopDetailsOpen = $state(false);

  const printCustomer = $derived(
    customers.find((c) => c.id === draft?.customerId) ?? null,
  );

  // Print is off until totals of a valid draft are back, so each line has
  // its values from Rust; 0 only covers a line that Rust left out.
  const printValues = (line: Line | ServiceLine) => {
    const price = shownPrice(line);
    const quantity = inputQuantity(line);
    const priced = price && { quantity, price };
    return {
      quantity,
      unitPrice: price?.unitPrice ?? 0,
      discount: priced ? lineDiscount(priced) : 0,
      total: priced ? lineTotal(priced) : 0,
    };
  };

  // Lines as on screen: a service is one row, its parts are included.
  const printRows = $derived<PrintRow[]>(
    draft
      ? [
          ...draft.services.map((s) => ({
            key: `service:${s.versionId}`,
            name: s.name,
            sub:
              s.versionNumber === null
                ? "Service · parts and labour included"
                : `Service v${s.versionNumber} · parts and labour included`,
            ...printValues(s),
          })),
          ...draft.lines.map((l) => ({
            key: lineKey(l.kind, l.id),
            name: l.name,
            sub: l.sku?.trim() ?? "",
            ...printValues(l),
          })),
        ]
      : [],
  );

  // Webview on macOS needs Rust print call; elsewhere window.print() is a
  // fallback when that call fails (as on PO page).
  async function printOrder() {
    if (printOff) return;
    try {
      await invoke("print_window");
    } catch {
      window.print();
    }
  }

  // ---- Adding and removing lines ----------------------------------------

  const lineKey = (kind: LineKind, id: number) => `${kind}:${id}`;

  // Value of the "add" picker: "<kind>:<id>", or "".
  let newLine = $state("");
  let newLineQuantity = $state<number | null>(1);
  const newLineKind = $derived(
    newLine ? (newLine.split(":")[0] as LineKind) : null,
  );
  const canAdd = $derived(!!newLineKind && quantityValid(newLineQuantity));

  // An item, labour or assembly already on the order can't be added twice.
  const onOrder = $derived(
    new Set(draft?.lines.map((l) => lineKey(l.kind, l.id)) ?? []),
  );

  const options = $derived<Record<LineKind, (Item | Labour | Assembly)[]>>({
    item: items,
    labour: labours,
    assembly: assemblies,
  });

  const lineOptions = $derived<SelectOption[]>(
    KINDS.flatMap((kind) =>
      options[kind].map((o) => {
        const key = lineKey(kind, o.id);
        return {
          value: key,
          label: o.name,
          hint: o.sku?.trim() || undefined,
          group: GROUP_LABEL[kind],
          disabled: onOrder.has(key),
        };
      }),
    ),
  );

  function addLine() {
    if (!draft || !newLineKind || !canAdd || stockBusy) return;
    const kind = newLineKind;
    const id = Number(newLine.split(":")[1]);
    const source = options[kind].find((o) => o.id === id);
    if (!source || onOrder.has(newLine) || newLineQuantity === null) return;

    const line: Line = {
      kind,
      id,
      name: source.name,
      sku: source.sku,
      archived: false,
      quantity: newLineQuantity,
      price: null,
      unitPrice: null,
    };
    enqueue([{ line, cause: { kind: "add" } }]);
  }

  function pushLine(line: Line) {
    if (!draft || onOrder.has(lineKey(line.kind, line.id))) return;
    draft.lines.push(line);
    // Keep table order of a loaded order: items, labour, assemblies.
    draft.lines.sort((a, b) => KINDS.indexOf(a.kind) - KINDS.indexOf(b.kind));
    newLine = "";
    newLineQuantity = 1;
  }

  function removeLine(index: number) {
    draft?.lines.splice(index, 1);
  }

  function removeService(index: number) {
    draft?.services.splice(index, 1);
  }

  // ---- "New item…" (SS-265) -----------------------------------------------

  let newItemOpen = $state(false);
  /** Name of record that "New item…" created; Banner shows it. */
  let createdName = $state<string | null>(null);

  /**
   * Line of a created item or labour, at top of its kind, quantity 1. New
   * record has no stock and no kit holds it, so no stock check runs: line
   * goes below zero as any other line.
   */
  function addCreated(created: CreatedRecord) {
    newItemOpen = false;
    if (!draft || created.type === "box") return;
    if (created.type === "item") items.push(created.record);
    else labours.push(created.record);
    const { record } = created;
    draft.lines.unshift({
      kind: created.type,
      id: record.id,
      name: record.name,
      sku: record.sku,
      quantity: 1,
      archived: false,
      price: null,
      unitPrice: null,
    });
    draft.lines.sort((a, b) => KINDS.indexOf(a.kind) - KINDS.indexOf(b.kind));
    createdName = record.name;
  }

  // ---- Shortage check (SS-258) ----------------------------------------------

  const STOCK_KIND: Partial<Record<LineKind, StockKind>> = {
    item: "Item",
    assembly: "Assembly",
  };

  /**
   * Why a line gets a check. "add": line is not on draft yet, a check adds
   * it. "raise" and "status": Cancel sets quantity or draft status back to
   * `before`.
   */
  type Cause =
    | { kind: "add" }
    | { kind: "raise"; before: number | null }
    | { kind: "status"; before: number };
  /**
   * A service line (Q29) gets a dialog per short item or assembly part, one
   * at a time; `done` holds parts whose dialog ended ("Item:3").
   */
  type CheckTask = { line: Line | ServiceLine; cause: Cause; done?: string[] };

  /** Item or assembly of a dialog: a line, or a part of a service line. */
  type StockTarget = { kind: StockKind; id: number; name: string };

  /** A target beyond stock: dialog shows it. */
  type Shortage = CheckTask & {
    target: StockTarget;
    needed: number;
    check: StockCheck;
  };

  let shortage = $state<Shortage | null>(null);
  /** A check runs or waits for its turn. */
  let checking = $state(false);
  let shortBusy = $state(false);
  let shortError = $state<string | null>(null);
  /** Kit of "Kit to unbuild" Select; null picks first kit. */
  let kitId = $state<number | null>(null);
  /** Quantity of a line when its input got focus. */
  let quantityBefore: number | null = null;
  // Checks run one at a time, in order. Cancel and a new load clear queue
  // and change token, so a check that ends after them does nothing.
  let queue: CheckTask[] = [];
  let running = false;
  let checkToken = 0;

  // Save and Cancel wait until no check runs and no dialog is open.
  const stockBusy = $derived(checking || shortage !== null);

  function dropChecks() {
    checkToken++;
    queue = [];
    running = false;
    checking = false;
    shortage = null;
  }

  function enqueue(tasks: CheckTask[]) {
    queue.push(...tasks);
    runChecks();
  }

  /** Lines that saved order holds: none unless its status takes stock. */
  const heldLines = (): Line[] =>
    !isNew && complete && takesStock(complete.serviceOrder.statusId)
      ? toLines(complete)
      : [];

  /**
   * Stock check of `task` with draft as it is now. Null: no check needed or
   * stock is enough. Undefined: check failed, error shows in Banner.
   */
  async function shortageOf(
    task: CheckTask,
  ): Promise<Shortage | null | undefined> {
    const { line, cause } = task;
    if (!draft || !takesStock(draft.statusId)) return null;
    if ("versionId" in line) return serviceShortageOf(task, line);
    const kind = STOCK_KIND[line.kind];
    if (!kind) return null;
    // A line removed while it waited needs no check.
    if (cause.kind !== "add" && !draft.lines.includes(line)) return null;
    const lines = cause.kind === "add" ? [...draft.lines, line] : draft.lines;
    const needed = neededStock(lines, heldLines(), line.kind, line.id);
    if (needed < 1) return null;
    try {
      const check = await invoke<StockCheck>("check_line_stock", {
        kind,
        id: line.id,
        quantity: needed,
      });
      const target = { kind, id: line.id, name: line.name };
      return check.missing > 0 ? { ...task, target, needed, check } : null;
    } catch (e) {
      saveError = errorText(e);
      return undefined;
    }
  }

  /** Quantity of service version `versionId` that saved order holds. */
  const heldServices = (versionId: number) =>
    (!isNew && complete && takesStock(complete.serviceOrder.statusId)
      ? complete.services?.find((s) => s.service.id === versionId)?.quantity
      : undefined) ?? 0;

  /**
   * First short part of `service` not in `task.done`, for services that a
   * save takes more of. Same results as `shortageOf`.
   */
  async function serviceShortageOf(
    task: CheckTask,
    service: ServiceLine,
  ): Promise<Shortage | null | undefined> {
    if (!draft?.services.includes(service)) return null;
    const needed = (service.quantity ?? 0) - heldServices(service.versionId);
    if (needed < 1) return null;
    try {
      const parts = await invoke<ServicePartStock[]>(
        "check_service_line_stock",
        { id: service.versionId, quantity: needed },
      );
      const part = parts.find(
        (p) => p.check.missing > 0 && !task.done?.includes(`${p.kind}:${p.id}`),
      );
      if (!part) return null;
      const target = { kind: part.kind, id: part.id, name: part.name };
      return { ...task, target, needed: part.quantity, check: part.check };
    } catch (e) {
      saveError = errorText(e);
      return undefined;
    }
  }

  /** Runs queued checks until queue is empty or a dialog opens. */
  async function runChecks() {
    if (running || shortage) return;
    const token = checkToken;
    running = true;
    checking = true;
    while (queue.length > 0) {
      const task = queue[0];
      queue = queue.slice(1);
      const found = await shortageOf(task);
      if (token !== checkToken) return;
      if (found === undefined) {
        queue = [];
      } else if (found) {
        kitId = null;
        shortError = null;
        shortage = found;
        break;
      } else if (task.cause.kind === "add" && !("versionId" in task.line)) {
        pushLine(task.line);
      }
    }
    running = false;
    checking = queue.length > 0;
  }

  function checkRaise(line: Line | ServiceLine) {
    const before = quantityBefore;
    quantityBefore = line.quantity;
    const quantity = line.quantity;
    if (quantity === null || !quantityValid(quantity)) return;
    if (before !== null && quantity <= before) return;
    enqueue([{ line, cause: { kind: "raise", before } }]);
  }

  /**
   * New draft status. From a status without stock to one that takes stock,
   * each service, item and assembly line gets a check (one per line in
   * queue), in table order.
   */
  function changeStatus(next: number) {
    if (!draft) return;
    const before = draft.statusId;
    draft.statusId = next;
    if (takesStock(before) || !takesStock(next)) return;
    queue = queue.filter((task) => task.cause.kind !== "status");
    const cause: Cause = { kind: "status", before };
    enqueue([
      ...draft.services.map((line) => ({ line, cause })),
      ...draft.lines
        .filter((line) => STOCK_KIND[line.kind])
        .map((line) => ({ line, cause })),
    ]);
  }

  const shortKits = $derived(shortage?.check.kits ?? []);
  const chosenKit = $derived(
    shortKits.find((k) => k.assemblyId === kitId) ?? shortKits[0] ?? null,
  );
  const kitOptions = $derived<SelectOption[]>(
    shortKits.map((k) => ({
      value: k.assemblyId,
      label: k.name,
      hint: `${k.stock} in stock`,
    })),
  );
  const canBuild = $derived(
    !!shortage &&
      shortage.check.buildShort.length === 0 &&
      !shortage.check.recipeEmpty,
  );

  // "Add anyway", and end of Unbuild N or Build N: keep line, next check.
  // A service line checks again first, for its next short part with stock
  // as it is now.
  function keepLine() {
    const open = shortage;
    shortage = null;
    if (open) {
      const { line, cause, target } = open;
      if ("versionId" in line) {
        const done = [...(open.done ?? []), `${target.kind}:${target.id}`];
        queue.unshift({ line, cause, done });
      } else if (cause.kind === "add") {
        pushLine(line);
      }
    }
    runChecks();
  }

  // Cancel of a status check sets status back and drops its other checks.
  function cancelShortage() {
    if (!shortage) return;
    const { line, cause } = shortage;
    if (cause.kind === "raise") line.quantity = cause.before;
    if (cause.kind === "status" && draft) {
      draft.statusId = cause.before;
      queue = queue.filter((task) => task.cause.kind !== "status");
    }
    shortage = null;
    runChecks();
  }

  /**
   * Builds or unbuilds kits, then keeps line. Stock move stays without Save,
   * so "Reorder" of lines reads reorder list again. After a refusal, dialog
   * shows stock as it is now.
   */
  async function moveKits(
    command: "build_assembly" | "unbuild_assembly",
    id: number,
    quantity: number,
  ) {
    const token = checkToken;
    shortBusy = true;
    shortError = null;
    try {
      await invoke<number>(command, { id, quantity });
      if (token === checkToken) keepLine();
    } catch (e) {
      shortError = e instanceof Error ? e.message : String(e);
      await refreshShortage(token);
    } finally {
      shortBusy = false;
      loadReorder();
    }
  }

  /** Reads stock of open dialog again; its error stays in dialog. */
  async function refreshShortage(token: number) {
    const open = shortage;
    if (!open) return;
    try {
      const check = await invoke<StockCheck>("check_line_stock", {
        kind: open.target.kind,
        id: open.target.id,
        quantity: open.needed,
      });
      if (token === checkToken && shortage === open) {
        shortage = { ...open, check };
      }
    } catch (e) {
      shortError = e instanceof Error ? e.message : String(e);
    }
  }

  function confirmShortage() {
    if (!shortage) return;
    if (shortage.target.kind === "Assembly") {
      if (canBuild)
        moveKits("build_assembly", shortage.target.id, shortage.check.build);
    } else if (chosenKit) {
      moveKits("unbuild_assembly", chosenKit.assemblyId, chosenKit.unbuild);
    } else {
      keepLine();
    }
  }

  /** Why Print is off (its tooltip); null: Print works. */
  const printOff = $derived(
    saving || resetting || stockBusy
      ? "Wait until current action ends"
      : !valid
        ? "Fix invalid fields first"
        : totalsError
          ? "Totals could not be computed"
          : shopError
            ? "Print header could not be read"
            : !totalsReady
              ? "Totals are loading"
              : !shop
                ? "Shop details are loading"
                : null,
  );

  // ---- Saving -------------------------------------------------------------

  // Save with status Fini waits for "Mark as Fini?" to be confirmed.
  let confirmingFini = $state(false);

  async function create() {
    if (!draft || !valid) return;
    saving = true;
    saveError = null;
    try {
      // List shows stock below zero itself (SS-260), so warnings stay unused.
      await invoke<ServiceOrderSaveResult>("create_complete_service_order", {
        order: toInput(0, draft),
      });
      await goto("/ServiceOrder");
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  async function update() {
    if (!order || !draft || !dirty || !valid || locked) return;
    saving = true;
    saveError = null;
    try {
      await invoke<ServiceOrderSaveResult>("update_complete_service_order", {
        order: toInput(order.id, draft),
      });
      await goto("/ServiceOrder");
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  function write() {
    if (isNew) create();
    else update();
  }

  function save() {
    if (saving || stockBusy) return;
    if (draft?.statusId === STATUS_FINISHED && (isNew || dirty) && valid)
      confirmingFini = true;
    else write();
  }

  // New: back to the list. Existing: drop the changes.
  function cancel() {
    if (stockBusy) return;
    dropChecks();
    createdName = null;
    if (isNew) {
      goto("/ServiceOrder");
    } else if (complete) {
      draft = toDraft(complete);
      resetDates();
    }
  }
</script>

{#snippet changedCell(line: Line | ServiceLine)}
  <td class="col-changed">
    {#if line.price ? priceChanged(line) : shownPrice(line)?.priceChanged}
      <span class="status-text status-text-awaiting">Changed</span>
    {/if}
  </td>
{/snippet}

<!-- Unit price, Discount and Total of an item, labour, assembly or service
     line; "—" on a new line until totals give its values -->
{#snippet priceCells(line: Line | ServiceLine)}
  {@const price = shownPrice(line)}
  {@const priced = price && { quantity: line.quantity, price }}
  {#if locked}
    <td class="col-price cell-money"
      >{price ? formatMoney(price.unitPrice) : "—"}</td
    >
  {:else}
    <td class="col-price">
      <div class="money-field">
        <span class="money-prefix">$</span>
        <input
          class="form-input price-input-sm"
          aria-invalid={!unitPriceValid(line)}
          type="number"
          min="0"
          step="0.01"
          aria-label="Unit price of {line.name}"
          bind:value={line.unitPrice}
        />
      </div>
    </td>
  {/if}
  <td class="cell-money">{priced ? discountText(lineDiscount(priced)) : "—"}</td>
  {#if showCost}
    <td class="cell-money">{price ? formatMoney(price.unitCost) : "—"}</td>
    <td class="cell-money">{priced ? moneyText(lineMargin(priced)) : "—"}</td>
  {/if}
  <td class="cell-money">{priced ? formatMoney(lineTotal(priced)) : "—"}</td>
{/snippet}

<section class="so-screen page-scroll">
  <div class="so-detail">
    {#if loading && !complete}
      <PageHeader
        backHref={back.href}
        backLabel={back.label}
        showTitle={false}
      />
      <p class="empty-state">Loading…</p>
    {:else if error}
      <PageHeader
        backHref={back.href}
        backLabel={back.label}
        showTitle={false}
      />
      <Banner tone="error">{error}</Banner>
    {:else if complete && order && draft}
      <div class="so-body">
        <div class="so-top">
          <PageHeader
            backHref={back.href}
            backLabel={back.label}
            title={isNew ? "New service order" : `Service order #${order.id}`}
          >
            {#snippet status()}
              {#if !isNew && savedStatus}
                <span class="status-pill {variant ? `status-pill-${variant}` : ''}">
                  {savedStatus}
                </span>
              {/if}
            {/snippet}
            {#snippet actions()}
              {#if !locked}
                <button
                  type="button"
                  class="btn btn-danger"
                  disabled={saving || stockBusy}
                  onclick={cancel}
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  form="so-form"
                  class="btn btn-success"
                  disabled={saving || stockBusy || !valid || (!isNew && !dirty)}
                >
                  {saving ? "Saving…" : isNew ? "Create" : "Save"}
                </button>
              {/if}
            {/snippet}
          </PageHeader>

          {#if locked}
            <Banner tone="info">
              This service order is finished and can no longer be changed.
            </Banner>
          {/if}
          {#if noPublishedVersion}
            <Banner tone="info">This service has no published version.</Banner>
          {/if}
          {#if saveError}
            <Banner tone="error">{saveError}</Banner>
          {/if}
          {#if appointmentsError}
            <Banner tone="error">
              Appointments could not be read: {appointmentsError}
            </Banner>
          {/if}
          {#if shopError && !isNew}
            <Banner tone="error">
              Print header could not be read, so Print is off: {shopError}
            </Banner>
          {/if}
          {#if createdName}
            <Banner tone="success" ondismiss={() => (createdName = null)}>
              {createdName} created and added.
            </Banner>
          {/if}

          <div class="order-tools">
            <label class="switch-label">
              <input
                type="checkbox"
                class="switch"
                role="switch"
                bind:checked={showCost}
              />
              Show cost
            </label>
            <div class="order-actions">
              {#if canReset}
                <button
                  type="button"
                  class="btn btn-secondary"
                  disabled={dirty || resetting || saving || stockBusy}
                  title={dirty ? "Save or cancel your changes first" : undefined}
                  onclick={resetPrices}
                >
                  {resetting ? "Resetting…" : "Reset prices"}
                </button>
              {/if}
              {#if locked}
                <button
                  type="button"
                  class="btn btn-secondary"
                  disabled={printOff !== null}
                  title={printOff ?? undefined}
                  onclick={printOrder}
                >
                  Print invoice
                </button>
              {:else if !isNew}
                <button
                  type="button"
                  class="btn btn-secondary"
                  disabled={printOff !== null}
                  title={printOff ?? undefined}
                  onclick={printOrder}
                >
                  Print quote
                </button>
              {/if}
              <button
                type="button"
                class="btn btn-secondary"
                onclick={() => (shopDetailsOpen = true)}
              >
                Shop details…
              </button>
            </div>
          </div>
        </div>

        <form
          id="so-form"
          class="so-main"
          onsubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <!-- A disabled fieldset makes every input in it read-only at once. -->
          <fieldset disabled={locked}>
            <div class="card card-pad-md">
              <dl>
                <dt><label class="input-label" for="so-status">Status</label></dt>
                <dd>
                  <Select
                    id="so-status"
                    options={statusOptions}
                    value={draft.statusId}
                    disabled={locked}
                    onchange={(v) => changeStatus(Number(v))}
                  />
                </dd>

                <dt>
                  <label class="input-label" for="so-date-created">
                    Creation date
                  </label>
                </dt>
                <dd>
                  <span class="date-field">
                    <input
                      id="so-date-created"
                      class="form-input"
                      aria-invalid={draft.dateCreated.trim() === "" ||
                        badDates.dateCreated}
                      type="date"
                      max={MAX_DATE}
                      bind:value={draft.dateCreated}
                      oninput={checkDate("dateCreated")}
                      onchange={checkDate("dateCreated")}
                      onblur={checkDate("dateCreated")}
                      required
                    />
                    <span class="date-field-icon">
                      <Icon name="calendar" size="sm" />
                    </span>
                  </span>
                </dd>

                <dt>
                  <label class="input-label" for="so-date-due">Due date</label>
                </dt>
                <dd>
                  <span class="date-field">
                    <input
                      id="so-date-due"
                      class="form-input"
                      aria-invalid={badDates.dateDue}
                      type="date"
                      max={MAX_DATE}
                      bind:value={draft.dateDue}
                      oninput={checkDate("dateDue")}
                      onchange={checkDate("dateDue")}
                      onblur={checkDate("dateDue")}
                    />
                    <span class="date-field-icon">
                      <Icon name="calendar" size="sm" />
                    </span>
                  </span>
                </dd>

                <dt>
                  <label class="input-label" for="so-employee">Employee</label>
                </dt>
                <dd>
                  <Select
                    id="so-employee"
                    options={employeeOptions}
                    value={draft.employeeId}
                    disabled={locked}
                    onchange={(v) => {
                      if (draft) draft.employeeId = v === null ? null : Number(v);
                    }}
                  />
                </dd>

                <dt>
                  <label class="input-label" for="so-customer">Customer</label>
                </dt>
                <dd>
                  <Select
                    id="so-customer"
                    options={customerOptions}
                    value={draft.customerId}
                    disabled={locked}
                    onchange={(v) => {
                      if (draft) draft.customerId = v === null ? null : Number(v);
                    }}
                  />
                </dd>
              </dl>
            </div>

            <div class="card card-pad-md">
              <dl>
                <dt>
                  <label class="input-label" for="so-notes-internal">
                    Internal notes
                  </label>
                </dt>
                <dd>
                  <input
                    id="so-notes-internal"
                    class="form-input"
                    placeholder="Only internal"
                    bind:value={draft.notesInternal}
                  />
                </dd>

                <dt>
                  <label class="input-label" for="so-notes-receipt">
                    Receipt notes
                  </label>
                </dt>
                <dd>
                  <input
                    id="so-notes-receipt"
                    class="form-input"
                    placeholder="Appears on receipts"
                    bind:value={draft.notesReceipt}
                  />
                </dd>
              </dl>
            </div>

            <!-- Contents table has its own card look; add line sits on top, so
                 large orders need no scrolling to add a line. -->
            <div class="contents-card">
              <div class="contents-head">
                <h2 class="card-title">Contents</h2>
                {#if !locked}
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    disabled={saving || stockBusy}
                    onclick={() => (newItemOpen = true)}
                  >
                    <Icon name="plus" size="sm" />
                    New item…
                  </button>
                {/if}
              </div>
              <table class="data-table contents-table">
                <!-- Fixed column widths; Name fills rest. -->
                <colgroup>
                  <col />
                  <col class="col-changed" />
                  <col class="col-qty" />
                  <col class="col-price" />
                  <col class="col-money" />
                  {#if showCost}
                    <col class="col-money" />
                    <col class="col-margin" />
                  {/if}
                  <col class={showCost ? "col-total-wide" : "col-money"} />
                  {#if !locked}<col class="col-action" />{/if}
                </colgroup>
                <thead>
                  <tr>
                    <!-- Changed column has no header: Name header spans it. -->
                    <th colspan="2">Name</th>
                    <th class="col-qty">Qty</th>
                    <th class="col-price" class:cell-money={locked}>
                      Unit price
                    </th>
                    <th class="cell-money">Discount</th>
                    {#if showCost}
                      <th class="cell-money">Unit cost</th>
                      <th class="cell-money">Margin</th>
                    {/if}
                    <th class="cell-money">Total</th>
                    {#if !locked}<th class="col-action"></th>{/if}
                  </tr>
                </thead>
                <tbody>
                  {#if !locked}
                    <tr class="add-row">
                      <td colspan="2">
                        <Select
                          ariaLabel="Item, labour or assembly to add"
                          placeholder="Add an item, labour or assembly…"
                          options={lineOptions}
                          value={newLine || null}
                          onchange={(v) => (newLine = v === null ? "" : String(v))}
                        />
                      </td>
                      <td class="col-qty">
                        <input
                          class="form-input qty-input-sm"
                          type="number"
                          min="1"
                          step="1"
                          aria-label="Quantity to add"
                          aria-invalid={!quantityValid(newLineQuantity)}
                          bind:value={newLineQuantity}
                          onkeydown={(e) => {
                            // Enter adds the line instead of submitting the form.
                            if (e.key === "Enter") {
                              e.preventDefault();
                              addLine();
                            }
                          }}
                        />
                      </td>
                      <td colspan={columnCount - 4}></td>
                      <td class="col-action">
                        <button
                          type="button"
                          class="btn btn-secondary btn-sm"
                          disabled={!canAdd || stockBusy}
                          onclick={addLine}
                        >
                          Add
                        </button>
                      </td>
                    </tr>
                  {/if}
                  {#each draft.services as service, index (service.versionId)}
                    <tr>
                      <td>
                        <span class="cell-primary-text">
                          {service.name}{service.versionNumber === null
                            ? ""
                            : ` · v${service.versionNumber}`}
                        </span>
                        <span class="cell-sub-text line-sub">
                          Service · {service.parts.length}
                          {service.parts.length === 1 ? "part" : "parts"}
                        </span>
                      </td>
                      {@render changedCell(service)}
                      <td class="col-qty">
                        {#if locked}
                          {service.quantity}
                        {:else}
                          <input
                            class="form-input qty-input-sm"
                            aria-invalid={!quantityValid(service.quantity)}
                            type="number"
                            min="1"
                            step="1"
                            aria-label="Quantity of {service.name}"
                            bind:value={draft.services[index].quantity}
                            onfocus={() => (quantityBefore = service.quantity)}
                            onchange={() => checkRaise(service)}
                          />
                        {/if}
                      </td>
                      {@render priceCells(service)}
                      {#if !locked}
                        <td class="col-action">
                          <button
                            type="button"
                            class="icon-btn icon-btn-ghost icon-btn-xs"
                            aria-label="Remove {service.name}"
                            title="Remove"
                            onclick={() => removeService(index)}
                          >
                            <Icon name="close" size="xs" />
                          </button>
                        </td>
                      {/if}
                    </tr>
                    {#each service.parts as part (`${part.kind}:${part.id}`)}
                      <tr class="part-row">
                        <td>
                          <span class="cell-primary-text">↳ {part.name}</span>
                          <span class="cell-sub-text line-sub part-sub"
                            >{`    ${KIND_LABEL[part.kind]}${part.sku?.trim() ? ` · ${part.sku.trim()}` : ""}`}</span
                          >
                        </td>
                        <td></td>
                        <td class="col-qty">
                          {part.quantity * (service.quantity ?? 0)}
                        </td>
                        {#if showCost}
                          <!-- Unit price, Discount, Unit cost, rest -->
                          <td colspan="2"></td>
                          <td class="cell-money">{formatMoney(part.unitCost)}</td>
                          <td colspan={columnCount - 6}></td>
                        {:else}
                          <td colspan={columnCount - 3}></td>
                        {/if}
                      </tr>
                    {/each}
                  {/each}
                  {#each draft.lines as line, index (lineKey(line.kind, line.id))}
                    <tr>
                      <td>
                        <span class="line-name">
                          <span class="line-title">
                            <span class="cell-primary-text">{line.name}</span>
                            {#if line.archived}
                              <span class="status-text status-text-awaiting"
                                >Archived</span
                              >
                            {/if}
                          </span>
                          {#if lineNeedsReorder(line, neededKeys, kitParts)}
                            <span class="status-text status-text-awaiting"
                              >Reorder</span
                            >
                          {/if}
                        </span>
                        <span class="cell-sub-text line-sub">
                          {KIND_LABEL[line.kind]}{line.sku?.trim()
                            ? ` · ${line.sku.trim()}`
                            : ""}
                        </span>
                      </td>
                      {@render changedCell(line)}
                      <td class="col-qty">
                        {#if locked}
                          {line.quantity}
                        {:else}
                          <input
                            class="form-input qty-input-sm"
                            aria-invalid={!quantityValid(line.quantity)}
                            type="number"
                            min="1"
                            step="1"
                            aria-label="Quantity of {line.name}"
                            bind:value={draft.lines[index].quantity}
                            onfocus={() => (quantityBefore = line.quantity)}
                            onchange={() => checkRaise(line)}
                          />
                        {/if}
                      </td>
                      {@render priceCells(line)}
                      {#if !locked}
                        <td class="col-action">
                          <button
                            type="button"
                            class="icon-btn icon-btn-ghost icon-btn-xs"
                            aria-label="Remove {line.name}"
                            title="Remove"
                            onclick={() => removeLine(index)}
                          >
                            <Icon name="close" size="xs" />
                          </button>
                        </td>
                      {/if}
                    </tr>
                  {/each}
                  {#if draft.services.length === 0 && draft.lines.length === 0}
                    <tr class="state-row">
                      <td colspan={columnCount}>
                        <p class="empty-state">Nothing on this order yet.</p>
                      </td>
                    </tr>
                  {/if}
                </tbody>
              </table>
            </div>
          </fieldset>
        </form>

        <div class="so-side">
          <OrderTotalsCard {totals} error={totalsError} {showCost} />
        </div>
      </div>

      {#if !isNew}
        <OrderPrint
          title={locked ? "Invoice" : "Quote"}
          shopName={shop?.shopName?.trim() ?? ""}
          address={shop?.address?.trim() ?? ""}
          orderId={order.id}
          date={draft.dateCreated}
          customer={printCustomer}
          notes={draft.notesReceipt.trim()}
          rows={printRows}
          totals={totalsReady ? totals : null}
        />
      {/if}
    {/if}
  </div>
</section>

{#if newItemOpen}
  <NewItemDialog
    types={["item", "labour"]}
    oncreated={addCreated}
    oncancel={() => (newItemOpen = false)}
  />
{/if}

{#if shopDetailsOpen}
  <ShopDetailsDialog
    onsaved={(settings) => {
      shop = settings;
      shopError = null;
      shopDetailsOpen = false;
    }}
    oncancel={() => (shopDetailsOpen = false)}
  />
{/if}

{#if confirmingFini}
  <Dialog
    title="Mark this service order as Fini?"
    tone="danger"
    confirmLabel="Mark as Fini"
    busy={saving}
    onconfirm={() => {
      confirmingFini = false;
      write();
    }}
    oncancel={() => (confirmingFini = false)}
  >
    <p>It can't be changed afterwards.</p>
  </Dialog>
{/if}

<!-- Shortage of a new or raised item or assembly line (SS-258), or of a
     part of a service line (SS-266) -->
{#if shortage}
  {@const check = shortage.check}
  {@const kitLine = shortage.target.kind === "Assembly"}
  <Dialog
    title="Not enough stock"
    confirmLabel={kitLine
      ? `Build ${check.build}`
      : chosenKit
        ? `Unbuild ${chosenKit.unbuild} ${chosenKit.name}`
        : "Add anyway"}
    confirmDisabled={kitLine && !canBuild}
    secondaryLabel={kitLine || chosenKit ? "Add anyway" : undefined}
    onsecondary={kitLine || chosenKit ? keepLine : undefined}
    busy={shortBusy}
    onconfirm={confirmShortage}
    oncancel={cancelShortage}
  >
    <div class="shortage">
      <p>
        Not enough {shortage.target.name}: {check.stock} in stock, {shortage.needed}
        needed.
      </p>
      {#if "versionId" in shortage.line}
        <p class="kv-note">Part of service {shortage.line.name}.</p>
      {/if}
      {#if kitLine}
        {#each check.buildShort as item (item.itemId)}
          <p class="help-text help-text-error">
            Not enough {item.name} to build {check.build}: {item.stock} in stock,
            {item.needed} needed.
          </p>
        {/each}
        {#if check.recipeEmpty}
          <p class="help-text help-text-error">
            Add items to this assembly before you build it.
          </p>
        {/if}
      {:else if !chosenKit}
        <p>No kit in stock contains this item.</p>
      {:else}
        {#if shortKits.length > 1}
          <div class="shortage-field">
            <label class="input-label" for="so-kit">Kit to unbuild</label>
            <Select
              id="so-kit"
              options={kitOptions}
              value={chosenKit.assemblyId}
              disabled={shortBusy}
              onchange={(v) => (kitId = Number(v))}
            />
          </div>
        {/if}
        {#if !chosenKit.covers}
          <p class="kv-note">
            Unbuild gives {chosenKit.gives} of {check.missing} missing.
          </p>
        {/if}
      {/if}
      {#if shortError}
        <Banner tone="error"><p>{shortError}</p></Banner>
      {/if}
    </div>
  </Dialog>
{/if}

<style>
  /* Own scroll container, as on the list pages */
  .so-screen {
    background: var(--bg-page);
  }
  /* Page shell detail at full page width, as list pages */
  .so-detail {
    box-sizing: border-box;
    width: 100%;
    padding: var(--layout-page-padding) var(--layout-page-gutter);
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }
  /* Detail with panel (SS-266): header, Banners and tools over main column;
     Totals card at side panel width starts at Order card. */
  .so-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--layout-side-panel-width);
    grid-template-areas:
      "top ."
      "main side";
    gap: var(--space-16) var(--space-24);
    align-items: start;
  }
  .so-top {
    grid-area: top;
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    min-width: 0;
  }
  .so-main {
    grid-area: main;
    min-width: 0;
  }
  .so-side {
    grid-area: side;
  }
  /* Main column needs 824 for 2 form columns (see dl below): sidebar 240 +
     gutters 32 + scrollbar 12 + 824 + gap 24 + panel 280 = 1412. Narrower
     window: Totals card goes under Contents, right-aligned. */
  @media (max-width: 1411px) {
    .so-body {
      grid-template-columns: minmax(0, 1fr);
      grid-template-areas:
        "top"
        "main"
        "side";
    }
    .so-side {
      justify-self: end;
      width: var(--layout-side-panel-width);
    }
  }

  /* The fieldset only groups the inputs; it has no look of its own. */
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    border: 0;
    padding: 0;
    margin: 0;
    min-width: 0;
  }

  /* Form grid, inline layout, 2 columns of label + field. Fields at least
     field width (240): sidebar 240 + gutters 32 + scrollbar 12 + card
     padding 32 + labels 240 + gaps 72 + fields 480 = 1108. Narrower
     window: 1 column. */
  dl {
    display: grid;
    grid-template-columns:
      var(--field-inline-label-width) minmax(0, 1fr)
      var(--field-inline-label-width) minmax(0, 1fr);
    align-items: center;
    gap: var(--space-12) var(--space-24);
    margin: 0;
  }
  @media (max-width: 1109px) {
    dl {
      grid-template-columns: var(--field-inline-label-width) minmax(0, 1fr);
    }
  }
  dt,
  dd {
    margin: 0;
    min-width: 0;
  }
  dd {
    overflow-wrap: anywhere;
  }
  dd > .form-input {
    width: 100%;
  }

  /* Contents title row: title left, "New item…" at right end (SS-265) */
  .contents-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
    padding: var(--space-12) var(--space-16);
  }
  .contents-head > .card-title {
    margin: 0;
  }

  /* Name, then line status "Reorder" at right end of Name column */
  .line-name {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-8);
  }
  .line-name .status-text {
    flex-shrink: 0;
  }
  /* Name, then "Archived" (SS-264) */
  .line-title {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-8);
  }

  /* Price columns (SS-266): Changed marker and Unit price at SKU width */
  .contents-table .col-changed,
  .contents-table .col-price {
    width: var(--table-col-sku-width);
  }
  .contents-table .col-qty {
    text-align: left;
  }
  /* Show cost on: Margin narrow, Total at SKU width */
  .contents-table .col-margin {
    width: var(--table-col-narrow-width);
  }
  .contents-table .col-total-wide {
    width: var(--table-col-sku-width);
  }
  /* Order tools row: Show cost left, order actions right */
  .order-tools {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
    min-height: var(--control-height-md);
  }
  .order-actions {
    display: flex;
    gap: var(--space-8);
  }
  /* Kind and SKU under name (Table cell primary-sub) */
  .line-sub {
    display: block;
  }
  /* Read-only part of a service line: muted, sub text keeps its indent */
  .part-row td,
  .part-row .cell-primary-text {
    color: var(--text-muted);
  }
  .part-sub {
    white-space: pre;
  }

  /* Number field sm with prefix "$" (F3) for a line price */
  .money-field {
    position: relative;
  }
  .money-prefix {
    position: absolute;
    top: 50%;
    left: var(--space-8);
    transform: translateY(-50%);
    font-size: var(--text-sm);
    color: var(--text-muted);
    pointer-events: none;
  }
  .price-input-sm {
    width: 100%;
    height: var(--control-height-sm);
    padding-left: calc(var(--space-8) + var(--space-12));
    text-align: right;
  }

  /* Shortage dialog body */
  .shortage {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }
  .shortage p {
    margin: 0;
  }
  .shortage-field {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }
</style>
