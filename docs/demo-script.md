# Demo script: presenter flow

Time: 10 to 15 minutes. Demo day: 2026-12-15.

Before the audience comes, do the setup of [demo-setup.md](demo-setup.md) up to step 11. Open 3 windows: the built desktop app, the booking page `http://localhost:5173/` and the staff page `http://localhost:5173/staff` (logged in as `admin`).

Each line gives what to click, then one sentence to say.

## 1. Login (30 s)

- Type `demo` and `Demo2026!`, then click **Login**.
- Say: "Soteria is the desktop app of the garage. Each employee logs in with an account."

## 2. Service Orders (3 min)

1. Click **Service Orders**.
   Say: "Each order moves through En attente, En cours and Fini. The Banner tells us that some parts are below zero."
2. Open order 15 of Emma Roy (En attente).
   Say: "The Drum Brake Shoe Set has the mark Changed: an employee lowered its price by hand."
3. Show the Oil Change Labour line ($34.99) and the totals card.
   Say: "A line keeps the price of the day an employee added it. The totals card gives taxes and the total."
4. Click **Print quote**, show the preview, then close it.
   Say: "The customer gets a quote with the name and address of the garage."

## 3. Inventory (2 min)

1. Click **Inventory**. Turn on **Show archived**.
   Say: "Archived records, like the Drum Brake Shoe Set, stay in the history. The list shows them in grey."
2. Turn off **Show archived**. Turn on **Low stock only**.
   Say: "With one switch, we see what is at or below its threshold, for example the Wiper Blade Pair."
3. Open the assembly **Wiper Service Kit**.
   Say: "A kit is an assembly of items: Build makes kits from items, Unbuild gives the items back."

## 4. Reorder list (2 min)

1. Click **Purchase Orders**, then **To reorder**.
   Say: "The app calculates what we must order, grouped by vendor, from stock, open orders and thresholds."
2. On the **Strut Mount Bearing** row, click the info button.
   Say: "PO-2026-007 arrives in time and counts. PO-2026-008 arrives after the need, so it is too late."

## 5. Services: publish a new price (1 min)

1. Click **Services**. Open **Spark Plug Service** (status "Unpublished changes").
   Say: "We now use 4 spark plugs, not 2, so the price changed, but customers still see the old version."
2. Click **Publish** and confirm.
   Say: "Publish makes a new version, and the desktop sends it to the web portal."

## 6. Web booking (3 min)

1. In the browser, **reload** the booking page.
   Say: "The booking page reads services when it loads: after a reload, Spark Plug Service shows the new price."
2. Book **Spark Plug Service** for a future date. Type a name and an email. Write down the appointment number (for example `RDV-000001`).
   Say: "A customer books online, with no phone call."
3. On the staff page, approve the booking.
   Say: "The garage staff approve each booking before it goes to the shop."

## 7. Desktop Refresh (1 min)

1. On the desktop, click **Appointments**, then **Refresh**.
   Say: "The approved booking comes to the desktop, next to today's appointments."
2. Click **Service Orders**. Open the new En attente order.
   Say: "The app made a service order with the booked service at its published price."

## 8. The customer cancels (1 min)

1. In the browser, open `http://localhost:5173/track`. Type the appointment number and the email, then cancel.
   Say: "The customer can cancel online with the appointment number and the email."
2. On the desktop, click **Refresh** on Appointments.
   Say: "The appointment leaves the calendar, and its service order goes to Archivé."

## 9. Staff hide a service (1 min)

1. On the staff Services page, turn off **Available** for one service. **Reload** the booking page.
   Say: "Staff can hide a service from booking without a change on the desktop."
2. Turn **Available** on again and reload.
   Say: "One switch, and the service is back."

## If something fails

- No new price on the web: reload the booking page.
- Error Banner on Appointments: click **Try again**.
- Still an error: restart the web backend (`cargo run` in `apps/web/backend`), then click **Try again**.
- The built app does not start: in `apps/desktop`, run `deno task tauri dev`.
