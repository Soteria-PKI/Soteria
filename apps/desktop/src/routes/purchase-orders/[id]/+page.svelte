<script lang="ts">
  import { untrack } from "svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import Banner from "$lib/components/Banner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import NewItemDialog, {
    type CreatedRecord,
  } from "$lib/components/NewItemDialog.svelte";
  import PageHeader from "$lib/components/PageHeader.svelte";
  import Select, { type SelectOption } from "$lib/components/Select.svelte";
  import {
    EDITABLE_STATUS,
    FINISHED_STATUS,
    IN_TRANSIT_STATUS,
    loadPoStatuses,
    statusName,
    statusVariantOf,
  } from "$lib/purchaseOrderStatus";
  import { nextOrderId } from "$lib/purchaseOrders";
  import { formatMoney } from "$lib/services";
  import { isMoney, NUMBER_ERROR } from "$lib/inventory";
  import {
    differences,
    differencesFileName,
    differenceText,
    toCsv,
  } from "$lib/differences";
  import type { CompletePurchaseOrder } from "$lib/types/CompletePurchaseOrder";
  import type { PoStatus } from "$lib/types/PoStatus";
  import type { Vendor } from "$lib/types/Vendor";
  import type { Item } from "$lib/types/Item";
  import type { ItemBox } from "$lib/types/ItemBox";
  import type { JuncItemVendor } from "$lib/types/JuncItemVendor";
  import type { JuncItemBoxVendor } from "$lib/types/JuncItemBoxVendor";

  // One item or item box on the order. `name` and `sku` are only for display.
  type LineKind = "item" | "itemBox";
  type Line = {
    kind: LineKind;
    id: number;
    name: string;
    sku: string | null;
    /** Record is archived (SS-264): line shows "Archived" and keeps working. */
    archived: boolean;
    quantity: number | null; // null while the quantity input is empty
    cost: number | null; // cost of one unit; empty is valid
    received: number | null; // set by receipt; empty on old Finished orders
  };

  // Vendor link of an item or a box, one shape for both.
  type VendorLink = {
    key: string;
    vendorId: number;
    cost: number | null;
    vendorSku: string | null;
  };

  // Editable copy of the order.
  type Draft = {
    name: string;
    vendorId: number | null;
    orderDate: string;
    arrivalDate: string;
    statusId: number;
    lines: Line[];
  };

  let complete = $state<CompletePurchaseOrder | null>(null);
  const po = $derived(complete?.purchaseOrder ?? null);
  let vendor = $state<Vendor | null>(null);
  let statuses = $state<PoStatus[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);

  let draft = $state<Draft | null>(null);
  let vendors = $state<Vendor[]>([]);
  let items = $state<Item[]>([]);
  let itemBoxes = $state<ItemBox[]>([]);
  let links = $state<VendorLink[]>([]);
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  // Vendor, item and box list load error; cancel() keeps it.
  let loadError = $state<string | null>(null);

  const num = (v: number | null | undefined) =>
    v === null || v === undefined ? null : Number(v);

  const lineKey = (kind: LineKind, id: number) => `${kind}:${id}`;

  // Items first, then item boxes, each in the order the backend sends
  // (sorted by name).
  const toLines = (c: CompletePurchaseOrder): Line[] => [
    ...c.items.map(({ item, quantity, cost, receivedQuantity }) => ({
      kind: "item" as const,
      id: Number(item.id),
      name: item.name,
      sku: item.sku,
      archived: item.archived ?? false,
      quantity: Number(quantity),
      cost: num(cost),
      received: num(receivedQuantity),
    })),
    ...c.itemBoxes.map(({ itemBox, quantity, cost, receivedQuantity }) => ({
      kind: "itemBox" as const,
      id: Number(itemBox.id),
      name: itemBox.name,
      sku: itemBox.sku,
      archived: itemBox.archived ?? false,
      quantity: Number(quantity),
      cost: num(cost),
      received: num(receivedQuantity),
    })),
  ];

  const toDraft = (c: CompletePurchaseOrder): Draft => ({
    name: c.purchaseOrder.name ?? "",
    vendorId: num(c.purchaseOrder.vendorId),
    orderDate: c.purchaseOrder.orderDate ?? "",
    arrivalDate: c.purchaseOrder.arrivalDate ?? "",
    statusId: Number(c.purchaseOrder.statusId),
    lines: toLines(c),
  });

  // Guards against a slow earlier response overwriting a newer one.
  let loadToken = 0;

  async function load(id: number) {
    const token = ++loadToken;
    loading = true;
    error = null;
    try {
      if (!Number.isInteger(id)) throw new Error("Invalid purchase order id");

      const [order, s] = await Promise.all([
        invoke<CompletePurchaseOrder | null>(
          "read_one_complete_purchase_order",
          { id },
        ),
        loadPoStatuses(),
      ]);
      if (!order) throw new Error(`Purchase order ${id} not found`);

      const vendorId = order.purchaseOrder.vendorId;
      const v =
        vendorId === null
          ? null
          : await invoke<Vendor | null>("read_one_vendor", {
              id: Number(vendorId),
            });

      if (token !== loadToken) return;
      statuses = s;
      complete = order;
      vendor = v;
      draft = toDraft(order);
    } catch (e) {
      if (token !== loadToken) return;
      complete = vendor = draft = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  // "/purchase-orders/temp-<uuid>" is an unsaved draft: nothing exists in the
  // database until the user clicks "Create".
  const TEMP_PREFIX = "temp-";
  const isNew = $derived(page.params.id?.startsWith(TEMP_PREFIX) ?? false);

  // A new order starts with the editable ("Pending") status, so the statuses
  // must be read first to know its id.
  async function initNew() {
    const token = ++loadToken; // drop any in-flight load
    loading = true;
    error = null;
    try {
      const s = await loadPoStatuses();
      const pending = s.find((st) => st.name === EDITABLE_STATUS);
      if (!pending)
        throw new Error(`The status "${EDITABLE_STATUS}" does not exist`);

      if (token !== loadToken) return;
      const blank: CompletePurchaseOrder = {
        purchaseOrder: {
          id: 0,
          orderId: "New purchase order",
          name: "",
          vendorId: null,
          orderDate: "",
          arrivalDate: null,
          statusId: pending.id,
        },
        items: [],
        itemBoxes: [],
      };
      statuses = s;
      complete = blank;
      vendor = null;
      draft = toDraft(blank);
    } catch (e) {
      if (token !== loadToken) return;
      complete = vendor = draft = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (token === loadToken) loading = false;
    }
  }

  // Re-runs only when the :id route param changes. The body is untracked so
  // the state it reads and writes (complete, draft, …) can't re-trigger it
  // and reset the form while the user is typing.
  $effect(() => {
    const id = page.params.id;
    untrack(() => {
      saveError = null;
      savedPath = null;
      createdName = null;
      cancelReceipt();
      if (id?.startsWith(TEMP_PREFIX)) initNew();
      else load(Number(id));
    });
  });

  // Name of the saved status (not the one picked in the form).
  const status = $derived(statusName(statuses, po?.statusId));
  const variant = $derived(statusVariantOf(status));
  const editable = $derived(status === EDITABLE_STATUS);
  // Receipt changed stock, so a Finished order is read-only, status too.
  const finished = $derived(status === FINISHED_STATUS);

  // The dropdown options are only needed when the form is editable.
  let optionsLoaded = false;
  /** Pickers and "New item…" need vendors, items and boxes. */
  let optionsReady = $state(false);
  $effect(() => {
    if (!editable || optionsLoaded) return;
    optionsLoaded = true;
    loadError = null;
    Promise.all([
      invoke<Vendor[]>("read_vendor"),
      invoke<Item[]>("read_active_item"),
      invoke<ItemBox[]>("read_active_item_box"),
      invoke<JuncItemVendor[]>("read_junc_item_vendor"),
      invoke<JuncItemBoxVendor[]>("read_junc_item_box_vendor"),
    ])
      .then(([v, i, b, itemLinks, boxLinks]) => {
        vendors = v;
        items = i;
        itemBoxes = b;
        links = [
          ...itemLinks.map((l) => ({
            key: lineKey("item", Number(l.itemId)),
            vendorId: Number(l.vendorId),
            cost: num(l.cost),
            vendorSku: l.vendorSku,
          })),
          ...boxLinks.map((l) => ({
            key: lineKey("itemBox", Number(l.itemBoxId)),
            vendorId: Number(l.vendorId),
            cost: num(l.cost),
            vendorSku: l.vendorSku,
          })),
        ];
        optionsReady = true;
      })
      .catch((e) => {
        optionsLoaded = false;
        loadError = String(e);
      });
  });

  const quantityValid = (q: number | null) =>
    q !== null && Number.isInteger(q) && q >= 1;

  // An emptied number input gives undefined, so == null covers both. At
  // most 2 decimals, same rule as inventory prices.
  const costValid = (c: number | null | undefined) => c == null || isMoney(c);

  const snapshot = (d: Draft) =>
    JSON.stringify({
      ...d,
      lines: d.lines.map((l) => ({ ...l, cost: l.cost ?? null })),
    });

  // WebKitGTK takes "12,50" in a number input, but its value reads as
  // empty. So ask cost inputs themselves; key "new" is add row.
  let form = $state<HTMLFormElement | null>(null);
  let badCosts = $state<string[]>([]);
  function recheckCosts() {
    if (!form) return;
    const bad: string[] = [];
    form
      .querySelectorAll<HTMLInputElement>("input[data-cost]")
      .forEach((input) => {
        if (input.validity.badInput) bad.push(input.dataset.cost ?? "");
      });
    if (bad.join() !== badCosts.join()) badCosts = bad;
  }
  // Saved costs by line key. A migrated cost with more decimals stays
  // valid while unchanged.
  const savedCosts = $derived(
    new Map<string, number | null>(
      (complete ? toLines(complete) : []).map((l) => [
        lineKey(l.kind, l.id),
        l.cost,
      ]),
    ),
  );
  function lineCostValid(line: Line) {
    const key = lineKey(line.kind, line.id);
    return (
      !badCosts.includes(key) &&
      (costValid(line.cost) || line.cost === savedCosts.get(key))
    );
  }

  const dirty = $derived(
    !!complete && !!draft && snapshot(draft) !== snapshot(toDraft(complete)),
  );
  const valid = $derived(
    !!draft &&
      draft.name.trim() !== "" &&
      draft.orderDate.trim() !== "" &&
      draft.lines.every((l) => quantityValid(l.quantity) && lineCostValid(l)),
  );

  // ---- Adding and removing lines ----------------------------------------

  // Value of the "add" picker: "item:<id>" or "itemBox:<id>", or null.
  let newLine = $state<number | string | null>(null);
  let newLineQuantity = $state<number | null>(1);
  let newLineCost = $state<number | null>(null);
  const newCostValid = $derived(
    !badCosts.includes("new") && costValid(newLineCost),
  );

  // Cost inputs come, go and change value without an input event.
  const costInputs = $derived(
    `${editable} ${draft ? snapshot(draft) : ""} ${newLineCost}`,
  );
  $effect(() => {
    if (costInputs) recheckCosts();
  });

  // Items and boxes already on the order can't be added a second time.
  const onOrder = $derived(
    new Set(draft?.lines.map((l) => lineKey(l.kind, l.id)) ?? []),
  );

  // Links to vendor of order, by line key.
  const vendorLinks = $derived(
    new Map(
      links
        .filter((l) => l.vendorId === draft?.vendorId)
        .map((l) => [l.key, l]),
    ),
  );
  const vendorName = $derived(
    vendors.find((v) => Number(v.id) === draft?.vendorId)?.name ?? "",
  );

  // "<vendor SKU> · <vendor cost>", each part only when it is there.
  const linkHint = (link: VendorLink) =>
    [
      link.vendorSku?.trim() ?? "",
      link.cost === null ? "" : formatMoney(link.cost),
    ]
      .filter((part) => part !== "")
      .join(" · ") || undefined;

  // Group "From <vendor>" (linked to vendor of order), then "Other items".
  // Items come before boxes in each group.
  const lineOptions = $derived.by<SelectOption[]>(() => {
    const fromVendor: SelectOption[] = [];
    const other: SelectOption[] = [];
    const sources = [
      ...items.map((source) => ({ kind: "item" as const, source })),
      ...itemBoxes.map((source) => ({ kind: "itemBox" as const, source })),
    ];
    for (const { kind, source } of sources) {
      const key = lineKey(kind, Number(source.id));
      const link = vendorLinks.get(key);
      const option = {
        value: key,
        label: source.name,
        disabled: onOrder.has(key),
      };
      if (link) {
        fromVendor.push({
          ...option,
          hint: linkHint(link),
          group: `From ${vendorName}`,
        });
      } else {
        other.push({
          ...option,
          hint: source.sku?.trim() || undefined,
          group: "Other items",
        });
      }
    }
    return [...fromVendor, ...other];
  });

  const vendorOptions = $derived<SelectOption[]>([
    { value: null, label: "—" },
    ...vendors.map((v) => ({ value: Number(v.id), label: v.name })),
  ]);

  // Only a receipt sets Finished.
  const statusOptions = $derived<SelectOption[]>(
    statuses
      .filter((s) => s.name !== FINISHED_STATUS)
      .map((s) => ({ value: Number(s.id), label: s.name })),
  );

  // A picked line takes cost of its vendor link as default; other items
  // start with an empty cost.
  function pickLine(value: number | string | null) {
    newLineCost =
      value === null ? null : (vendorLinks.get(String(value))?.cost ?? null);
  }

  function addLine() {
    if (
      !draft ||
      newLine === null ||
      !quantityValid(newLineQuantity) ||
      !newCostValid
    )
      return;
    const key = String(newLine);
    const [kind, rawId] = key.split(":") as [LineKind, string];
    const id = Number(rawId);
    const source =
      kind === "item"
        ? items.find((i) => Number(i.id) === id)
        : itemBoxes.find((b) => Number(b.id) === id);
    if (!source || onOrder.has(key)) return;

    draft.lines.push({
      kind,
      id,
      name: source.name,
      sku: source.sku,
      archived: false,
      quantity: newLineQuantity,
      cost: newLineCost ?? null,
      received: null,
    });
    newLine = null;
    newLineQuantity = 1;
    newLineCost = null;
  }

  // Enter adds a line, not a form submit.
  function addOnEnter(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      addLine();
    }
  }

  function removeLine(index: number) {
    draft?.lines.splice(index, 1);
  }

  // ---- "New item…" (SS-265) -----------------------------------------------

  let newItemOpen = $state(false);
  /** Name of record that "New item…" created; Banner shows it. */
  let createdName = $state<string | null>(null);

  /**
   * Line of a created item or box at top of its kind (items before boxes, as
   * a read gives them), quantity 1, cost of dialog. With a
   * vendor, record has a link to it, so picker lists it under that vendor.
   */
  function addCreated(created: CreatedRecord) {
    newItemOpen = false;
    if (!draft || created.type === "labour") return;
    const kind: LineKind = created.type === "item" ? "item" : "itemBox";
    if (created.type === "item") items.push(created.record);
    else itemBoxes.push(created.record);
    const { record } = created;
    if (draft.vendorId !== null) {
      links.push({
        key: lineKey(kind, record.id),
        vendorId: draft.vendorId,
        cost: record.cost,
        vendorSku: null,
      });
    }
    draft.lines.unshift({
      kind,
      id: record.id,
      name: record.name,
      sku: record.sku,
      quantity: 1,
      cost: record.cost,
      received: null,
      archived: false,
    });
    draft.lines.sort(
      (a, b) => Number(a.kind === "itemBox") - Number(b.kind === "itemBox"),
    );
    createdName = record.name;
  }

  // ---- Saving -------------------------------------------------------------

  // Body of create_complete_purchase_order / update_complete_purchase_order.
  const toInput = (d: Draft, id: number, orderId: string) => {
    const linesOf = (kind: LineKind) =>
      d.lines
        .filter((l) => l.kind === kind)
        .map((l) => ({ id: l.id, quantity: l.quantity, cost: l.cost ?? null }));
    return {
      purchaseOrder: {
        id,
        orderId,
        name: d.name.trim(),
        vendorId: d.vendorId,
        orderDate: d.orderDate,
        arrivalDate: d.arrivalDate.trim() || null,
        statusId: d.statusId,
      },
      items: linesOf("item"),
      itemBoxes: linesOf("itemBox"),
    };
  };

  async function create() {
    if (!draft || !valid) return;
    saving = true;
    saveError = null;
    try {
      const orderId = await nextOrderId();
      const id = await invoke<number>("create_complete_purchase_order", {
        order: toInput(draft, 0, orderId),
      });
      await goto(`/purchase-orders/${id}`, { replaceState: true });
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  // A new order goes back to the list; an existing one drops its changes.
  function cancel() {
    if (isNew) goto("/purchase-orders");
    else if (complete) draft = toDraft(complete);
    saveError = null;
    createdName = null;
  }

  async function save() {
    if (isNew) return create();
    if (!po || !draft || !dirty || !valid) return;
    saving = true;
    saveError = null;
    try {
      await invoke("update_complete_purchase_order", {
        order: toInput(draft, Number(po.id), po.orderId),
      });
      await load(Number(po.id)); // re-read so the page reflects what was saved
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  // ---- Receive check (In Transit) -----------------------------------------

  // Typed quantity and "Counted" tick of each line, by line key. Page state
  // only: nothing is saved until "Confirm receipt".
  type Count = { received: number | null; counted: boolean };
  let receiving = $state(false);
  let counts = $state<Record<string, Count>>({});

  const inTransit = $derived(status === IN_TRANSIT_STATUS);
  const savedLines = $derived(complete ? toLines(complete) : []);

  const receivedValid = (q: number | null | undefined) =>
    q != null && Number.isInteger(q) && q >= 0;

  const countOf = (line: Line) => counts[lineKey(line.kind, line.id)];

  // "2 short", "1 over"; empty when quantities match or none is typed yet.
  function countNote(line: Line): string {
    const received = countOf(line)?.received;
    if (!receivedValid(received) || line.quantity === null) return "";
    const difference = (received as number) - line.quantity;
    if (difference < 0) return `${-difference} short`;
    if (difference > 0) return `${difference} over`;
    return "";
  }

  // An order with no lines has nothing to receive.
  const allCounted = $derived(
    savedLines.length > 0 &&
      savedLines.every((l) => {
        const count = countOf(l);
        return !!count && count.counted && receivedValid(count.received);
      }),
  );

  function startReceipt() {
    const start: Record<string, Count> = {};
    for (const l of savedLines) {
      start[lineKey(l.kind, l.id)] = { received: null, counted: false };
    }
    counts = start;
    saveError = null;
    receiving = true;
  }

  function cancelReceipt() {
    receiving = false;
    counts = {};
    saveError = null;
  }

  // After a reload: counts of lines still on order stay, a new line starts
  // empty. Not In Transit any more ends receipt.
  function keepCounts() {
    if (!inTransit) {
      cancelReceipt();
      return;
    }
    const next: Record<string, Count> = {};
    for (const l of savedLines) {
      const key = lineKey(l.kind, l.id);
      next[key] = counts[key] ?? { received: null, counted: false };
    }
    counts = next;
  }

  async function confirmReceipt() {
    if (!po || !receiving || !allCounted) return;
    const id = Number(po.id);
    const linesOf = (kind: LineKind) =>
      savedLines
        .filter((l) => l.kind === kind)
        .map((l) => ({ id: l.id, receivedQuantity: countOf(l).received }));
    saving = true;
    saveError = null;
    try {
      await invoke("receive_purchase_order", {
        receipt: {
          purchaseOrderId: id,
          items: linesOf("item"),
          itemBoxes: linesOf("itemBox"),
        },
      });
      cancelReceipt();
      await load(id);
    } catch (e) {
      const refused = e instanceof Error ? e.message : String(e);
      // Order may have changed (lines, status) since it was read.
      await load(id);
      keepCounts();
      saveError = refused;
    } finally {
      saving = false;
    }
  }

  // ---- Finished order: Differences table ---------------------------------

  // Short and over lines; none on old orders with no received quantities.
  const differenceRows = $derived(
    finished
      ? differences(
          savedLines.map((l) => ({
            name: l.name,
            sku: l.sku,
            ordered: l.quantity ?? 0,
            received: l.received,
          })),
        )
      : [],
  );

  // "8 of 10 received" on a short line of a Finished order.
  const shortNote = (line: Line) =>
    finished &&
    line.received !== null &&
    line.quantity !== null &&
    line.received < line.quantity
      ? `${line.received} of ${line.quantity} received`
      : "";

  let savedPath = $state<string | null>(null);

  // Webview on macOS needs Rust print call; elsewhere window.print() is a
  // fallback when that call fails.
  async function saveAsPdf() {
    try {
      await invoke("print_window");
    } catch {
      window.print();
    }
  }

  async function saveAsCsv() {
    if (!po) return;
    saveError = null;
    savedPath = null;
    try {
      // null when user cancels "Save as" dialog
      savedPath = await invoke<string | null>("save_text_file", {
        fileName: differencesFileName(po.orderId),
        contents: toCsv(differenceRows),
      });
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<!-- Contents table (C16): own card look, below form card. Add line sits at
     top, so a large order needs no scroll to add a line. -->
{#snippet linesTable(lines: Line[], canEdit: boolean)}
  <div class="contents-card">
    <div class="contents-head">
      <h2 class="card-title">Contents</h2>
      {#if canEdit}
        <button
          type="button"
          class="btn btn-secondary btn-sm"
          disabled={saving || !optionsReady}
          onclick={() => (newItemOpen = true)}
        >
          <Icon name="plus" size="sm" />
          New item…
        </button>
      {/if}
    </div>
    <table class="data-table contents-table">
      <thead>
        <tr>
          <th class="col-type">Type</th>
          <th>Name</th>
          <th class="col-sku">SKU</th>
          <th class="col-qty">Qty</th>
          <th class="col-money cell-money">Cost</th>
          {#if canEdit}<th class="col-action"></th>{/if}
        </tr>
      </thead>
      <tbody>
        {#if canEdit}
          <tr class="add-row">
            <td colspan="3">
              <Select
                options={lineOptions}
                bind:value={newLine}
                onchange={pickLine}
                placeholder="Add an item or box…"
                ariaLabel="Item or box to add"
              />
            </td>
            <td class="col-qty">
              <input
                class="form-input qty-input-sm"
                aria-invalid={!quantityValid(newLineQuantity)}
                type="number"
                min="1"
                step="1"
                aria-label="Quantity to add"
                bind:value={newLineQuantity}
                onkeydown={addOnEnter}
              />
            </td>
            <td class="col-money">
              <div class="money-field">
                <span class="money-prefix">$</span>
                <input
                  class="form-input cost-input-sm"
                  aria-invalid={!newCostValid}
                  type="number"
                  min="0"
                  step="0.01"
                  aria-label="Cost to add"
                  data-cost="new"
                  bind:value={newLineCost}
                  onkeydown={addOnEnter}
                />
              </div>
              {#if !newCostValid}
                <span class="help-text help-text-error cost-error">
                  {NUMBER_ERROR.cost}
                </span>
              {/if}
            </td>
            <td class="col-action">
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                disabled={newLine === null ||
                  !quantityValid(newLineQuantity) ||
                  !newCostValid}
                onclick={addLine}
              >
                Add
              </button>
            </td>
          </tr>
        {/if}
        {#each lines as line, index (lineKey(line.kind, line.id))}
          <tr>
            <td class="cell-sub-text">
              {line.kind === "item" ? "Item" : "Box"}
            </td>
            <td>
              <span class="cell-primary-text">{line.name}</span>
              {#if line.archived}
                <span class="status-text status-text-awaiting line-note"
                  >Archived</span
                >
              {/if}
              {#if shortNote(line)}
                <span class="status-text status-text-awaiting line-note">
                  {shortNote(line)}
                </span>
              {/if}
            </td>
            <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
            <td class="col-qty">
              {#if canEdit && draft}
                <input
                  class="form-input qty-input-sm"
                  aria-invalid={!quantityValid(line.quantity)}
                  type="number"
                  min="1"
                  step="1"
                  aria-label="Quantity of {line.name}"
                  bind:value={draft.lines[index].quantity}
                />
              {:else}
                {line.quantity}
              {/if}
            </td>
            <td class="col-money cell-money">
              {#if canEdit && draft}
                <div class="money-field">
                  <span class="money-prefix">$</span>
                  <input
                    class="form-input cost-input-sm"
                    aria-invalid={!lineCostValid(line)}
                    type="number"
                    min="0"
                    step="0.01"
                    aria-label="Cost of {line.name}"
                    data-cost={lineKey(line.kind, line.id)}
                    bind:value={draft.lines[index].cost}
                  />
                </div>
                {#if !lineCostValid(line)}
                  <span class="help-text help-text-error cost-error">
                    {NUMBER_ERROR.cost}
                  </span>
                {/if}
              {:else}
                {line.cost === null ? "—" : formatMoney(line.cost)}
              {/if}
            </td>
            {#if canEdit}
              <td class="col-action">
                <button
                  type="button"
                  class="icon-btn icon-btn-ghost icon-btn-sm"
                  aria-label="Remove {line.name}"
                  title="Remove"
                  onclick={() => removeLine(index)}
                >
                  <Icon name="close" />
                </button>
              </td>
            {/if}
          </tr>
        {:else}
          <tr class="state-row">
            <td colspan={canEdit ? 6 : 5}>
              <p class="empty-state">No items on this order.</p>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/snippet}

<!-- Receive check: ordered qty, typed received qty and "Counted" tick of each
     line. A line with another qty shows "2 short" or "1 over". -->
{#snippet receiveTable(lines: Line[])}
  <div class="contents-card">
    <h2 class="card-title">Contents</h2>
    <table class="data-table contents-table">
      <thead>
        <tr>
          <th class="col-type">Type</th>
          <th>Name</th>
          <th class="col-sku">SKU</th>
          <th class="col-qty">Ordered</th>
          <th class="col-received">Received</th>
          <th class="col-counted">Counted</th>
        </tr>
      </thead>
      <tbody>
        {#each lines as line (lineKey(line.kind, line.id))}
          {@const count = countOf(line)}
          {@const note = countNote(line)}
          <tr>
            <td class="cell-sub-text">
              {line.kind === "item" ? "Item" : "Box"}
            </td>
            <td>
              <span class="cell-primary-text">{line.name}</span>
              {#if line.archived}
                <span class="status-text status-text-awaiting line-note"
                  >Archived</span
                >
              {/if}
              {#if note}
                <span class="status-text status-text-awaiting line-note">
                  {note}
                </span>
              {/if}
            </td>
            <td class="cell-sub-text">{line.sku?.trim() || "—"}</td>
            <td class="col-qty">{line.quantity}</td>
            <td class="col-received">
              {#if count}
                <input
                  class="form-input qty-input-sm"
                  aria-invalid={(count.counted || count.received != null) &&
                    !receivedValid(count.received)}
                  type="number"
                  min="0"
                  step="1"
                  aria-label="Received quantity of {line.name}"
                  bind:value={counts[lineKey(line.kind, line.id)].received}
                />
              {/if}
            </td>
            <td class="col-counted">
              {#if count}
                <input
                  class="counted-check"
                  type="checkbox"
                  aria-label="{line.name} counted"
                  bind:checked={counts[lineKey(line.kind, line.id)].counted}
                />
              {/if}
            </td>
          </tr>
        {:else}
          <tr class="state-row">
            <td colspan="6">
              <p class="empty-state">No items on this order.</p>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/snippet}

{#snippet statusField()}
  {#if finished || receiving}
    <dt class="input-label">Status</dt>
    <dd class="field-value">{status}</dd>
  {:else if draft}
    <dt><label class="input-label" for="po-status">Status</label></dt>
    <dd>
      <Select
        id="po-status"
        options={statusOptions}
        value={draft.statusId}
        onchange={(v) => {
          if (draft) draft.statusId = Number(v);
        }}
      />
    </dd>
  {/if}
{/snippet}

{#snippet dateInput(id: string, field: "orderDate" | "arrivalDate", required: boolean)}
  {#if draft}
    <div class="date-field">
      <input
        {id}
        class="form-input"
        aria-invalid={required && draft[field].trim() === ""}
        type="date"
        bind:value={draft[field]}
        {required}
      />
      <span class="date-field-icon"><Icon name="calendar" size="sm" /></span>
    </div>
  {/if}
{/snippet}

{#snippet actions()}
  {#if receiving}
    <button
      type="button"
      class="btn btn-danger"
      disabled={saving}
      onclick={cancelReceipt}
    >
      Cancel
    </button>
    <button
      type="button"
      class="btn btn-success"
      disabled={saving || !allCounted}
      onclick={confirmReceipt}
    >
      {saving ? "Saving…" : "Confirm receipt"}
    </button>
  {:else}
    {#if inTransit}
      <button
        type="button"
        class="btn btn-primary"
        disabled={saving || dirty}
        title={dirty ? "Save or cancel changes first" : ""}
        onclick={startReceipt}
      >
        Receive
      </button>
    {/if}
    <button
      type="button"
      class="btn btn-danger"
      disabled={saving}
      onclick={cancel}
    >
      Cancel
    </button>
    <button
      type="submit"
      form="po-form"
      class="btn btn-success"
      disabled={saving || !valid || (!isNew && !dirty)}
    >
      {saving ? "Saving…" : isNew ? "Create" : "Save"}
    </button>
  {/if}
{/snippet}

{#snippet statusPill()}
  {#if status}
    <span class="status-pill {variant ? `status-pill-${variant}` : ''}">
      {status}
    </span>
  {/if}
{/snippet}

<section class="po-detail">
  {#if loading && !complete}
    <PageHeader
      backHref="/purchase-orders"
      backLabel="Back to purchase orders"
      showTitle={false}
    />
    <p class="empty-state">Loading…</p>
  {:else if error}
    <PageHeader
      backHref="/purchase-orders"
      backLabel="Back to purchase orders"
      showTitle={false}
    />
    <Banner tone="error">{error}</Banner>
  {:else if complete && po && draft}
    <PageHeader
      backHref="/purchase-orders"
      backLabel="Back to purchase orders"
      title={po.orderId}
      status={statusPill}
      actions={finished ? undefined : actions}
    />

    {#if loadError}
      <Banner tone="error">{loadError}</Banner>
    {/if}
    {#if saveError}
      <Banner tone="error">{saveError}</Banner>
    {/if}
    {#if createdName}
      <Banner tone="success" ondismiss={() => (createdName = null)}>
        {createdName} created and added.
      </Banner>
    {/if}
    {#if savedPath}
      <Banner tone="success" ondismiss={() => (savedPath = null)}>
        Saved to {savedPath}
      </Banner>
    {/if}

    <form
      id="po-form"
      class="po-form"
      novalidate
      bind:this={form}
      oninput={recheckCosts}
      onsubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <div class="card card-pad-md">
        <dl class="form-grid">
          {#if editable}
            <dt><label class="input-label" for="po-name">Name</label></dt>
            <dd>
              <input
                id="po-name"
                class="form-input"
                aria-invalid={draft.name.trim() === ""}
                bind:value={draft.name}
                required
              />
            </dd>

            <dt><label class="input-label" for="po-vendor">Vendor</label></dt>
            <dd>
              <Select
                id="po-vendor"
                options={vendorOptions}
                value={draft.vendorId}
                onchange={(v) => {
                  if (!draft) return;
                  draft.vendorId = v === null ? null : Number(v);
                  // Default cost of add row follows link to new vendor.
                  pickLine(newLine);
                }}
              />
            </dd>

            <dt><label class="input-label" for="po-ordered">Ordered</label></dt>
            <dd>{@render dateInput("po-ordered", "orderDate", true)}</dd>

            <dt><label class="input-label" for="po-arrival">Arrival</label></dt>
            <dd>{@render dateInput("po-arrival", "arrivalDate", false)}</dd>
          {:else}
            <!-- In Transit: only status can change. Finished: nothing can. -->
            {#if po.name?.trim()}
              <dt class="input-label">Name</dt>
              <dd class="field-value">{po.name}</dd>
            {/if}

            {#if vendor?.name?.trim()}
              <dt class="input-label">Vendor</dt>
              <dd class="field-value">{vendor.name}</dd>
            {/if}

            {#if po.orderDate?.trim()}
              <dt class="input-label">Ordered</dt>
              <dd class="field-value">{po.orderDate}</dd>
            {/if}

            {#if po.arrivalDate?.trim()}
              <dt class="input-label">Arrival</dt>
              <dd class="field-value">{po.arrivalDate}</dd>
            {/if}
          {/if}

          {@render statusField()}
        </dl>
      </div>

      {#if editable}
        {@render linesTable(draft.lines, true)}
      {:else if receiving}
        {@render receiveTable(savedLines)}
      {:else}
        {@render linesTable(toLines(complete), false)}
      {/if}
    </form>

    {#if differenceRows.length > 0}
      <!-- Print ("Save as PDF") shows only this area: PO header and table. -->
      <div class="print-area">
        <div class="print-header">
          <h1 class="page-title">{po.orderId}</h1>
          <dl class="form-grid">
            {#if po.name?.trim()}
              <dt class="input-label">Name</dt>
              <dd class="field-value">{po.name}</dd>
            {/if}
            {#if vendor?.name?.trim()}
              <dt class="input-label">Vendor</dt>
              <dd class="field-value">{vendor.name}</dd>
            {/if}
            {#if po.orderDate?.trim()}
              <dt class="input-label">Ordered</dt>
              <dd class="field-value">{po.orderDate}</dd>
            {/if}
            {#if po.arrivalDate?.trim()}
              <dt class="input-label">Arrival</dt>
              <dd class="field-value">{po.arrivalDate}</dd>
            {/if}
            <dt class="input-label">Status</dt>
            <dd class="field-value">{status}</dd>
          </dl>
        </div>

        <div class="contents-card">
          <div class="differences-head">
            <h2 class="card-title">Differences</h2>
            <div class="differences-actions">
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                onclick={saveAsPdf}
              >
                Save as PDF
              </button>
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                onclick={saveAsCsv}
              >
                Save as Excel (.csv)
              </button>
            </div>
          </div>
          <table class="data-table contents-table">
            <thead>
              <tr>
                <th>Item</th>
                <th class="col-sku">SKU</th>
                <th class="col-qty">Ordered</th>
                <th class="col-qty">Received</th>
                <th class="col-qty">Difference</th>
              </tr>
            </thead>
            <tbody>
              {#each differenceRows as row, index (index)}
                <tr>
                  <td><span class="cell-primary-text">{row.name}</span></td>
                  <td class="cell-sub-text">{row.sku.trim() || "—"}</td>
                  <td class="col-qty">{row.ordered}</td>
                  <td class="col-qty">{row.received}</td>
                  <td class="col-qty">
                    <span
                      class="status-text {row.difference < 0
                        ? 'status-text-critical'
                        : 'status-text-awaiting'}"
                    >
                      {differenceText(row.difference)}
                    </span>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {/if}
  {/if}
</section>

{#if newItemOpen && draft}
  <NewItemDialog
    types={["item", "box"]}
    {items}
    vendor={draft.vendorId === null
      ? null
      : { id: draft.vendorId, name: vendorName }}
    oncreated={addCreated}
    oncancel={() => (newItemOpen = false)}
  />
{/if}

<style>
  /* Detail page at full page width, as list pages: page padding and gutter */
  .po-detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    box-sizing: border-box;
    width: 100%;
    padding: var(--layout-page-padding) var(--layout-page-gutter);
  }
  .po-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }

  /* Form grid, inline layout, 2 columns of label + field. Narrower window
     (same breakpoint as SO edit): 1 column. */
  .form-grid {
    display: grid;
    grid-template-columns:
      max-content minmax(0, 1fr)
      max-content minmax(0, 1fr);
    align-items: center;
    gap: var(--space-12) var(--space-24);
    margin: var(--space-8) 0;
  }
  @media (max-width: 1109px) {
    .form-grid {
      grid-template-columns: max-content minmax(0, 1fr);
    }
  }
  dt {
    display: flex;
  }
  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  dd .form-input {
    width: 100%;
  }
  /* Read-only field: value text, no box */
  .field-value {
    font-size: var(--text-sm);
    color: var(--text-title);
  }

  /* Number field sm with prefix "$" (F3) for a line cost */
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
  /* Differences card: title left, save buttons right */
  .differences-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-12);
    padding: var(--space-12) var(--space-16);
  }
  .differences-head > .card-title {
    margin: 0;
  }
  .differences-actions {
    display: flex;
    gap: var(--space-8);
  }

  /* PO header of print area: on paper only */
  .print-header {
    display: none;
  }
  @media print {
    .print-header {
      display: block;
      margin-bottom: var(--space-16);
    }
  }

  /* Receive check columns */
  .col-received {
    width: calc(var(--field-qty-width) + var(--space-24));
    text-align: right;
  }
  .col-counted {
    width: var(--table-col-type-width);
    text-align: center;
  }
  .counted-check {
    width: var(--space-16);
    height: var(--space-16);
    margin: 0;
    accent-color: var(--accent-primary);
    vertical-align: middle;
  }
  .line-note {
    margin-left: var(--space-8);
  }

  /* Help text (F10) under a cost input of a table cell */
  .cost-error {
    display: block;
    margin-top: var(--space-4);
  }

  .cost-input-sm {
    width: 100%;
    height: var(--control-height-sm);
    padding-left: calc(var(--space-8) + var(--space-12));
    text-align: right;
  }
</style>
