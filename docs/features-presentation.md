# Soteria features: presentation list

The short list for the 20-minute presentation: 10 features in 5 parts, one part for each presenter. The full list is [features.md](features.md), and the demo flow is [demo-script.md](demo-script.md).

Each feature has 4 parts:

- **Difficulty:** the problem.
- **Why it is hard:** the cause of the problem.
- **Before:** how the code did it before.
- **Now:** how the code does it now (the solution).

Time: one feature takes about 45 seconds to say, so a part of 2 features takes about 1.5 minutes. If time is short, say only "Difficulty" and "Now", and keep the other 2 lines for questions.

| Part | Presenter | Theme | Shown in the demo |
| --- | --- | --- | --- |
| 1 | | Service orders | Demo step 2 |
| 2 | | Services | Demo step 5 |
| 3 | | Inventory and purchasing | Demo steps 3 and 4 |
| 4 | | Web portal | Demo steps 6 and 9 |
| 5 | | Desktop app and web portal together | Demo steps 6, 7 and 8 |

## Part 1: Service orders

**Stock and assemblies on service orders**: an order "En cours" or "Fini" takes items for its item lines and built assemblies for its assembly lines.
- **Difficulty:** When an order goes back to "En attente", it must give back exactly what it took from the inventory.
- **Why it is hard:** An assembly's recipe can change while an order holds stock, so the app can't just use an assembly's recipe as a refence. It must use the concrete items that make up an assembly, at the time it's inserted into the SO. 
- **Before:** `held_stock` read the current recipe in `junc_assembly_item` at each change. A recipe change returned different items to the inventory than the order took.
- **Now:** An assembly line takes built assemblies from `assembly.quantity` and never reads the recipe. `move_stock` moves only the difference between before and after.

**Frozen prices, totals and taxes**: each order line keeps its price, and a card shows the subtotal, the discounts, each tax and the total.
- **Difficulty:** An old quote must keep its prices when prices change. A service line has parts with different tax classes.
- **Why it is hard:** Prices change over time, and one service line mixes parts with different taxes.
- **Before:** A line in `junc_service_order_item` stored only its target and quantity. The order page showed no price, no total and no tax.
- **Now:** Each line saves `unit_price`, cost and discount when the user adds it (SS-266). `tax_shares` splits a service line over its parts and taxes each part.

## Part 2: Services

**Service versions**: "Publish" saves a service as a numbered version, and bookings and orders point to that version.
- **Difficulty:** A new price must not change existing bookings. The app must also show what changed since the last publish.
- **Why it is hard:** A booking needs the old copy of a service, but the service page needs the new copy.
- **Before:** Each service was one row in the `service` table, with no version or price. Appointments pointed to that row with `service_id`, so an edit of a service also applied to its old bookings.
- **Now:** `publish_service` copies the working copy into a new row with a `version_of` link. Bookings and orders point to that frozen row, and the app compares the two.

**Archive and restore**: users archive services, orders and inventory records in place of a delete, and restore them later.
- **Difficulty:** Old orders and versions still link to archived records. An archived assembly can still have built assemblies in stock.
- **Why it is hard:** A delete breaks every old order and version that links to the record, but the record must also leave the lists.
- **Before:** The `define_table_crud` macro gave items, labour and assemblies a plain `DELETE`. SS-258, SS-259 and SS-262 disabled it, and nothing hid a record in its place.
- **Now:** `archive_inventory` sets an `archived` flag and keeps all links, and the pickers show only active records. For built assemblies in stock, the user chooses unbuild or discard.

## Part 3: Inventory and purchasing

**Vendor links and receiving**: an item can have several vendors, and a received purchase order adds the counted quantities to stock.
- **Difficulty:** The old database had one vendor for each item. A delivery can also have too few or too many units.
- **Why it is hard:** Existing databases already hold one vendor for each item, so the change must move that data without loss.
- **Before:** Each item and box had one `vendor_id` column. The status "Received" changed only the `status_id` of the order, and the stock stayed the same.
- **Now:** Link tables, for example `junc_item_vendor`, hold several vendors for each item or box. A migration copies the old data into them. `receive_purchase_order` adds the counted quantities to stock.

**Reorder calculation**: the reorder list suggests what to buy, grouped by vendor, and makes the purchase orders.
- **Difficulty:** An open purchase order helps only when it arrives before the shop needs the stock.
- **Why it is hard:** The need and the delivery each have a date, so the app must compare the dates, not only the quantities.
- **Before:** The first reorder list (SS-260) used only the stock and the threshold in `suggested_quantity`. It did not count open purchase orders.
- **Now:** `needed_by` gives each need a date: the appointment, else the due date minus 2 days, else today. `count_on_order` counts only orders that arrive in time (SS-263).

## Part 4: Web portal

**Booking checks**: a customer books a service on the web. The server refuses a past time, a hidden service or a taken time.
- **Difficulty:** The free times on the screen can be old when the customer sends the request.
- **Why it is hard:** Two customers can see the same free time and send their requests at almost the same moment.
- **Before:** SS-243 built this feature new. Before it, the web portal showed only "Hello world" in `App.svelte`, and the web backend had no source code.
- **Now:** `AppointmentScheduler::request` checks the time, the service and the overlap in one database transaction. A refusal sends a `ScheduleConflict`, and the page loads the free times again.

**Staff session and role checks**: staff log in to approve or reject bookings, and only administrators manage accounts and services.
- **Difficulty:** A person can send a request directly to the server and skip the checks of the pages.
- **Why it is hard:** The checks of a page run in the browser of the user, so the user can change or skip them.
- **Before:** SS-243 built this feature new. Before it, the web backend was an empty `deno.json` package, with no login, no accounts and no roles.
- **Now:** `CurrentStaff` reads the `soteria_session` cookie on each staff request and finds the account. Administrator requests also call `require_administrator`, and scripts cannot read the cookie.

## Part 5: Desktop app and web portal together

**Services push to the web**: "Publish", "Archive" and "Restore" on the desktop send the service to the web portal.
- **Difficulty:** The web portal can be down. A publish must never fail because of that.
- **Why it is hard:** The desktop and the web portal are 2 programs on 2 computers. The network between them can fail at any time.
- **Before:** No desktop code sent a service to the web. The web portal kept its own services, and its staff made them in `ServicesPage`.
- **Now:** The desktop saves the change first, then `push_after_change` sends it in the background. An empty `web_sent_version_id` marks the service "not sent", and the next sync sends it again.

**Appointments pull from the web, with the "New" marker**: approved bookings come to the desktop as appointments with a service order, marked "New".
- **Difficulty:** The app must get only the changes since the last sync. A cancel on the web must also undo the local work.
- **Why it is hard:** The web keeps changing the same appointments. The desktop must not miss a change, apply one twice, or lose its own work.
- **Before:** Appointments came only from test data in `data_test.sql`. The desktop side of the web branch was a booking client that sent requests with `request_portal_appointment`.
- **Now:** The sync asks only for changes after `web_cursor`, the time of the last sync. A new appointment gets `is_new`, and a cancel archives its waiting service order.
