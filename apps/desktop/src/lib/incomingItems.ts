// Logic of the "Incoming Items" page (SS-228): the items and item boxes that
// were ordered from a vendor but haven't arrived yet.
//
// Purchase orders exist in two versions while the branches are being merged:
// - in main, an order has a text `status` and a single `itemId` or
//   `itemBoxId` (or `boxId`);
// - in SS-212, an order has a `statusId` (po_status table) and several item
//   and item box lines, read with `read_complete_purchase_order`.
// Both are turned into the same `OrderLine` list, so the rest of the logic
// doesn't depend on the version. Once SS-212 is in main, the first version
// can be removed.
//
// The shapes below only list the fields used here, so they keep working when
// the generated types in lib/types change.

// The Rust commands send ids as numbers, even where the generated types say
// bigint.
type Id = bigint | number | null | undefined;

/** An item or an item box, as read_item and read_item_box send them. */
export type ProductData = {
  id: Id;
  name: string;
  sku: string | null;
  quantity: Id;
  vendorId: Id;
};

/** The fields that a purchase order has in both versions. */
type OrderData = {
  id: Id;
  orderId: string;
  name: string;
  vendorId: Id;
  orderDate: string;
  arrivalDate: string | null;
};

/** A purchase order as read_purchase_order sends it in main. */
export type SimpleOrderData = OrderData & {
  status?: string | null;
  itemId?: Id;
  itemBoxId?: Id;
  boxId?: Id;
};

/** A purchase order as read_complete_purchase_order sends it (SS-212). */
export type CompleteOrderData = {
  purchaseOrder: OrderData & { statusId: Id };
  items: { item: ProductData; quantity: Id }[];
  itemBoxes: { itemBox: ProductData; quantity: Id }[];
};

/** A row of the po_status table (SS-212). */
export type StatusData = { id: Id; name: string };

export type VendorData = { id: Id; name: string };

/** One product of a purchase order, the same for both versions. */
export type OrderLine = {
  order: OrderData;
  status: string | null;
  productType: "Item" | "Box" | null;
  product: ProductData | null;
  quantityOrdered: number | null;
};

/** Where an incoming item is compared to its expected arrival date. */
export type ArrivalState = "in-transit" | "pending" | "overdue";

/** An item or an item box that was ordered but hasn't arrived yet. */
export type IncomingItem = {
  key: string;
  /** Database id of purchase order, for its detail page. */
  orderId: number | null;
  orderNumber: string;
  orderName: string;
  productName: string;
  productType: "Item" | "Box" | null;
  sku: string | null;
  quantityOrdered: number | null;
  currentStock: number | null;
  vendorName: string | null;
  orderDate: string;
  arrivalDate: string | null;
  daysUntilArrival: number | null;
  status: string;
  state: ArrivalState;
};

const toNumber = (id: Id): number | null =>
  id === null || id === undefined ? null : Number(id);

const sameId = (a: Id, b: Id) => {
  const first = toNumber(a);
  return first !== null && first === toNumber(b);
};

/** Lines of the purchase orders of main (one product per order at most). */
export function linesFromSimpleOrders(
  orders: SimpleOrderData[],
  items: ProductData[],
  itemBoxes: ProductData[],
): OrderLine[] {
  return orders.map((order) => {
    const item = items.find((i) => sameId(i.id, order.itemId));
    const itemBoxId = order.itemBoxId ?? order.boxId;
    const itemBox = itemBoxes.find((b) => sameId(b.id, itemBoxId));

    return {
      order,
      status: order.status ?? null,
      productType: item ? "Item" : itemBox ? "Box" : null,
      product: item ?? itemBox ?? null,
      quantityOrdered: null,
    };
  });
}

/** Lines of the complete purchase orders of SS-212 (one per item or box). */
export function linesFromCompleteOrders(
  orders: CompleteOrderData[],
  statuses: StatusData[],
): OrderLine[] {
  return orders.flatMap((complete) => {
    const order = complete.purchaseOrder;
    const status =
      statuses.find((s) => sameId(s.id, order.statusId))?.name ?? null;

    const lines: OrderLine[] = [
      ...complete.items.map((line) => ({
        order,
        status,
        productType: "Item" as const,
        product: line.item,
        quantityOrdered: toNumber(line.quantity),
      })),
      ...complete.itemBoxes.map((line) => ({
        order,
        status,
        productType: "Box" as const,
        product: line.itemBox,
        quantityOrdered: toNumber(line.quantity),
      })),
    ];

    // An order without lines still shows, with its own name.
    return lines.length > 0
      ? lines
      : [
          {
            order,
            status,
            productType: null,
            product: null,
            quantityOrdered: null,
          },
        ];
  });
}

const MILLISECONDS_PER_DAY = 24 * 60 * 60 * 1000;

/** Today's date as "YYYY-MM-DD", in the computer's time zone. */
export function today(): string {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  return `${now.getFullYear()}-${month}-${day}`;
}

/** Days from one "YYYY-MM-DD" date to another (negative if "to" is earlier). */
export function daysBetween(from: string, to: string): number {
  return Math.round(
    (Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) /
      MILLISECONDS_PER_DAY,
  );
}

const isReceived = (status: string | null) =>
  status?.trim().toLowerCase() === "received";

/**
 * Builds the list of items on their way to the inventory, from the lines of
 * the purchase orders that are not received yet. The list is sorted by
 * expected arrival date (orders without a date come last).
 */
export function findIncomingItems(
  lines: OrderLine[],
  vendors: VendorData[],
  currentDate: string,
): IncomingItem[] {
  const incomingItems: IncomingItem[] = [];

  for (const {
    order,
    status,
    productType,
    product,
    quantityOrdered,
  } of lines) {
    if (isReceived(status)) continue;

    // The vendor comes from the purchase order, or else from the product.
    const vendorId = order.vendorId ?? product?.vendorId;
    const vendor = vendors.find((v) => sameId(v.id, vendorId));

    const daysUntilArrival =
      order.arrivalDate === null
        ? null
        : daysBetween(currentDate, order.arrivalDate);

    let state: ArrivalState = "pending";
    if (daysUntilArrival !== null && daysUntilArrival < 0) {
      state = "overdue";
    } else if (status?.toLowerCase().includes("transit")) {
      state = "in-transit";
    }

    incomingItems.push({
      key: `${toNumber(order.id)}-${productType ?? "order"}-${toNumber(product?.id)}`,
      orderId: toNumber(order.id),
      orderNumber: order.orderId,
      orderName: order.name,
      productName: product?.name ?? order.name,
      productType,
      sku: product?.sku ?? null,
      quantityOrdered,
      currentStock: toNumber(product?.quantity),
      vendorName: vendor?.name ?? null,
      orderDate: order.orderDate,
      arrivalDate: order.arrivalDate,
      daysUntilArrival,
      status: status?.trim() || "Pending",
      state,
    });
  }

  return incomingItems.sort((a, b) => {
    if (a.arrivalDate === b.arrivalDate) {
      return (
        a.orderNumber.localeCompare(b.orderNumber) ||
        a.productName.localeCompare(b.productName)
      );
    }
    if (a.arrivalDate === null) return 1;
    if (b.arrivalDate === null) return -1;
    return a.arrivalDate.localeCompare(b.arrivalDate);
  });
}

/** Short text that says when the item should arrive, e.g. "In 3 days". */
export function arrivalText(daysUntilArrival: number | null): string {
  if (daysUntilArrival === null) return "No arrival date yet";
  if (daysUntilArrival === 0) return "Today";
  if (daysUntilArrival === 1) return "Tomorrow";
  if (daysUntilArrival > 1) return `In ${daysUntilArrival} days`;
  if (daysUntilArrival === -1) return "1 day late";
  return `${-daysUntilArrival} days late`;
}
