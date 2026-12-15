# Soteria features: presentation list

The short list for the 20-minute presentation: 10 features in 5 parts, one part for each presenter. Each part takes about 1 minute: about 30 seconds for each feature. The full list is [features.md](features.md), and the demo flow is [demo-script.md](demo-script.md).

For each feature, say what it does, then the difficulty, then the solution.

| Part | Presenter | Theme | Shown in the demo |
| --- | --- | --- | --- |
| 1 | | Service orders | Demo step 2 |
| 2 | | Services | Demo step 5 |
| 3 | | Inventory and purchasing | Demo steps 3 and 4 |
| 4 | | Web portal | Demo steps 6 and 9 |
| 5 | | Desktop app and web portal together | Demo steps 6, 7 and 8 |

## Part 1: Service orders

**Stock and kits on service orders**: an order "En cours" or "Fini" takes items for its item lines and kits for its assembly lines.
- **Difficulty:** The old code calculated the stock from the current recipe of the assembly. So a return could give back other items than the order took.
- **Solution:** Each line remembers the items or kits that it took, and only the difference moves.

**Frozen prices, totals and taxes**: each order line keeps its price, and a card shows the subtotal, the discounts, each tax and the total.
- **Difficulty:** An old quote must keep its prices when prices change. A service line has parts with different tax classes.
- **Solution:** A line saves its price, cost and discount when the user adds it. The app splits a service line over its parts and calculates each tax.

## Part 2: Services

**Service versions**: "Publish" saves a service as a numbered version, and bookings and orders point to that version.
- **Difficulty:** A new price must not change existing bookings. The app must also show what changed since the last publish.
- **Solution:** The working copy and its versions are rows in one table. The app compares the working copy with the newest version and shows "Unpublished changes".

**Archive and restore**: users archive services, orders and inventory records in place of a delete, and restore them later.
- **Difficulty:** Old orders and versions still link to archived records. An archived assembly can still have kits in stock.
- **Solution:** Archived records stay in the database, but lists and pickers hide them. The user chooses to unbuild or discard the kits.

## Part 3: Inventory and purchasing

**Vendor links and receiving**: an item can have several vendors, and a received purchase order adds the counted quantities to stock.
- **Difficulty:** The old database had one vendor for each item. A delivery can also have too few or too many units.
- **Solution:** New link tables hold the vendors, and a migration moved the old data. Each line gets a "Counted" tick, and a differences table lists the short and over lines.

**Reorder calculation**: the reorder list suggests what to buy, grouped by vendor, and makes the purchase orders.
- **Difficulty:** An open purchase order helps only when it arrives before the shop needs the stock.
- **Solution:** Each need gets a date: the appointment, else the due date minus 2 days, else today. Only purchase orders that arrive in time count.

## Part 4: Web portal

**Booking checks**: a customer books a service on the web. The server refuses a past time, a hidden service or a taken time.
- **Difficulty:** The free times on the screen can be old when the customer sends the request.
- **Solution:** The server checks again in one database transaction. After a refusal, the page loads the free times again.

**Staff session and role checks**: staff log in to approve or reject bookings, and only administrators manage accounts and services.
- **Difficulty:** A person can send a request directly to the server and skip the checks of the pages.
- **Solution:** The server reads the session cookie and checks the role on each request. Scripts cannot read the cookie.

## Part 5: Desktop app and web portal together

**Services push to the web**: "Publish", "Archive" and "Restore" on the desktop send the service to the web portal.
- **Difficulty:** The web portal can be down. A publish must never fail because of that.
- **Solution:** The desktop app saves the change first and sends it in the background. A "not sent" mark makes the next sync send it again.

**Appointments pull from the web, with the "New" marker**: approved bookings come to the desktop as appointments with a service order, marked "New".
- **Difficulty:** The app must get only the changes since the last sync. A cancel on the web must also undo the local work.
- **Solution:** The app keeps the time of the last sync and asks only for later changes. A cancel archives the waiting service order, and opening an item clears "New".
