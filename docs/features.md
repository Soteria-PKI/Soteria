# Soteria features

Soteria is a desktop app for a garage or shop, and a web portal for its customers and staff. This list is for new team members, and it shows what each page and each shared feature does. Each feature tells what it does, its most important difficulty, and how the team solved it. Chapter 1 and chapter 2 each separate the desktop app and the web portal.

## Contents

- [Chapter 1: Features of each page](#chapter-1-features-of-each-page)
  - [Desktop app](#desktop-app)
    - [Login](#login)
    - [Register](#register)
    - [App shell and side menu](#app-shell-and-side-menu)
    - [Service orders list](#service-orders-list)
    - [Service order edit](#service-order-edit)
    - [Services list](#services-list)
    - [Service detail](#service-detail)
    - [Inventory list](#inventory-list)
    - [Inventory create](#inventory-create)
    - [Inventory edit](#inventory-edit)
    - [Purchase orders list](#purchase-orders-list)
    - [Purchase order detail](#purchase-order-detail)
    - [Reorder list](#reorder-list)
    - [Incoming items](#incoming-items)
    - [Appointments](#appointments)
  - [Web portal](#web-portal)
    - [Booking](#booking)
    - [Tracking](#tracking)
    - [Staff login](#staff-login)
    - [Staff appointments](#staff-appointments)
    - [Staff accounts](#staff-accounts)
    - [Staff services](#staff-services)
- [Chapter 2: Features across several pages](#chapter-2-features-across-several-pages)
  - [Desktop app](#desktop-app-1)
    - [Login session and page guard (desktop)](#login-session-and-page-guard-desktop)
    - [Design system and shared components](#design-system-and-shared-components)
    - [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts)
    - [Stock and kits on service orders](#stock-and-kits-on-service-orders)
    - [Prices: calculated, manual and frozen](#prices-calculated-manual-and-frozen)
    - [Service versions](#service-versions)
    - [Archive and restore](#archive-and-restore)
    - [Vendor links and receiving](#vendor-links-and-receiving)
    - [Reorder calculation and "Reorder" on order lines](#reorder-calculation-and-reorder-on-order-lines)
    - [New item from an order line](#new-item-from-an-order-line)
    - [Tags](#tags)
    - [SKU uniqueness across inventory types](#sku-uniqueness-across-inventory-types)
    - [Generic table commands and typed data](#generic-table-commands-and-typed-data)
    - [Appointments make service orders](#appointments-make-service-orders)
    - [Printing and file export](#printing-and-file-export)
    - [Database migrations at start](#database-migrations-at-start)
    - [Test data for a new database](#test-data-for-a-new-database)
    - [Safe forms: unsaved changes and late answers](#safe-forms-unsaved-changes-and-late-answers)
  - [Web portal](#web-portal-1)
    - [Staff session and role checks](#staff-session-and-role-checks)
    - [Page addresses and access by role](#page-addresses-and-access-by-role)
    - [Shared error format of the web API](#shared-error-format-of-the-web-api)
    - [Times in UTC, shown in local time](#times-in-utc-shown-in-local-time)
    - [Generated TypeScript types of the web API](#generated-typescript-types-of-the-web-api)
  - [Both apps](#both-apps)
    - [Services push to the web](#services-push-to-the-web)
    - [Appointments pull from the web](#appointments-pull-from-the-web)
- [Glossary](#glossary)

## Chapter 1: Features of each page

### Desktop app

#### Login

The Login page lets a user open the desktop app with a username and a password.

- **Log in**: the user types a username and a password, and the app opens "Service orders".
  - **Difficulty:** The page must show a clear error for each problem. But it must not tell an attacker which part of a wrong pair is wrong.
  - **Solution:** An empty field gets its own message, for example "The username is missing.". The Rust backend returns only true or false, so a wrong pair gets one Banner "Invalid username or password…".
- **"Account created" notice**: after Register creates an account, the Login page shows "Your account was created. You can now log in.".
  - **Difficulty:** The Register page must give a one-time message to the Login page. The two pages share no data store.
  - **Solution:** Register opens `/login?registered` (login with flag). The Login page reads this flag from the address and shows a green Banner.
- **Login session and page guard**: see [Login session and page guard (desktop)](#login-session-and-page-guard-desktop).

#### Register

The Register page lets a new user create an account on this computer.

- **Create an account with live password rules**: the form lists the password rules and marks each rule as met while the user types.
  - **Difficulty:** The screen and the Rust backend must use the same rules. Two copies of the numbers can become different.
  - **Solution:** The Rust backend keeps the only copy of the rules in `PASSWORD_REQUIREMENTS` (password rule list) and sends it to the page. The page checks the typed password, and the Rust backend checks it again.
- **Safe storage of usernames and passwords**: the database never keeps a username or a password as plain text.
  - **Difficulty:** The login check must find the account by its username. But the username must not be readable in the database.
  - **Solution:** The Rust backend keeps the username as a SHA-256 hash, which ignores case and end spaces. It keeps the password as an Argon2 hash with a random salt.

#### App shell and side menu

The app shell is the frame around every page after login, with the side menu on the left.

- **Module navigation**: the side menu links to Inventory, Incoming Items, Purchase Orders, Service Orders, Services and Appointments.
  - **Difficulty:** A detail page, for example `/purchase-orders/12`, has its own address. The menu must still show "Purchase Orders" as the active item.
  - **Solution:** The function `isActive` (marks active link) accepts the exact path and also any path under it. The team also deleted an old fixed badge "142" and a debug message.
- **Collapse to icon rail**: a button folds the menu to a narrow rail of icons, with a tooltip on each icon.
  - **Difficulty:** The collapse must look smooth. A screen reader must still read the name of each link in the narrow rail.
  - **Solution:** The icons show in both states, and the text label stays in the page but fades out. The tooltip shows only in the narrow rail.
- **User menu and log out**: a click on the initials at the bottom of the menu opens "Signed in as" and "Log out".
  - **Difficulty:** Usernames can be "branis.nezlioui" or can contain accented letters. The open menu must also close at a click outside it or at the Escape key.
  - **Solution:** The function `userInitials` (makes avatar letters) splits the name at spaces, dots, dashes and underscores, and keeps accented letters whole. Window handlers for clicks and keys close the menu.
- **Start page by login state**: the address `/` opens "Service orders" for a logged-in user and the Login page for all other users.
  - **Difficulty:** The app has no Home page. A wrong redirect can send a logged-in user back to Login in a loop.
  - **Solution:** The start route checks the session username and sends the user to one of the two pages. The team deleted the Home menu item.
- **Only inner areas scroll**: see [Design system and shared components](#design-system-and-shared-components).

#### Service orders list

This page shows all service orders, which are the work jobs of the shop. The user can move each order to its next step.

- **Status tabs**: the tabs "All", "En attente", "En cours" and "Fini" filter the list, and each tab shows its number of orders.
  - **Difficulty:** The status names come from the database, in French. The tab labels must always agree with these names.
  - **Solution:** The page reads the status names from the database when it opens. The code keeps only the status numbers as fixed values, in TypeScript and in Rust.
- **Order of the rows**: the list shows "Fini" orders first, then "En cours", then "En attente", and sorts each group by order number.
  - **Difficulty:** A status change moves an order to a different group.
  - **Solution:** The page sorts the rows again after each status change. Archived orders always go to the end of the list.
- **Status arrows**: a next arrow and a previous arrow on each row change the status of the order directly in the list.
  - **Difficulty:** A status change also changes stock, because "En cours" and "Fini" orders take parts from stock. "Fini" also locks the order.
  - **Solution:** The Rust backend moves the stock in the same step as the status change. Before "Fini", a dialog asks "Mark as Fini?".
- **Below-zero Banner**: a red Banner shows how many records have stock below zero, with a "See reorder list" button.
  - **Difficulty:** The number must agree with the "Needed for SO's" rows of the reorder list. Two reads can also run at the same time.
  - **Solution:** The Banner uses the same Rust backend command and the same helper as the reorder list. A token keeps only the newest answer.
- **Contents column**: each row shows the names of its items, labour and assemblies.
  - **Difficulty:** The names of a large order do not fit in one table cell.
  - **Solution:** The cell shows the names on one line. A tooltip shows all names, one name on each line.
- **Search**: see [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts).
- **Archive and "Show archived"**: see [Archive and restore](#archive-and-restore).
- **Clickable rows**: see [Design system and shared components](#design-system-and-shared-components).

#### Service order edit

This page creates a new service order or changes an existing order, with its contents, prices and printed documents.

- **Order fields**: the user sets the customer, the employee, the created date, the due date and the status on one page. For invalid dates, see [Safe forms: unsaved changes and late answers](#safe-forms-unsaved-changes-and-late-answers).
- **Contents lines**: the user adds items, labour and assemblies, each with a quantity.
  - **Difficulty:** A large order has many lines. The user must not scroll down to add a new line.
  - **Solution:** The add line is at the top of the Contents table. The picker disables records that are already on the order, so each record shows only once.
- **Service lines with parts**: a service line shows the service name, its version and its price, with its parts under it.
  - **Difficulty:** A service is a bundle of parts. Stock and taxes come from these parts, not from the service itself.
  - **Solution:** The line points to one published version of the service. The user cannot change the parts, and the line quantity multiplies the part quantities.
- **Shortage dialog**: when stock is too low for a line, a dialog offers kit actions ("Unbuild N", "Build N"), "Add anyway" or "Cancel".
  - **Difficulty:** Many stock checks can start at the same time. A late answer must not act after the user clicks "Cancel".
  - **Solution:** The checks wait in a queue and run one at a time. "Cancel" clears the queue and changes a token, and "Save" waits until no check runs.
- **Hand price with "Changed" marker**: the user can type a different unit price on a line, and the line then shows "Changed".
  - **Difficulty:** The page asks the Rust backend for new prices after each change. A typed price must stay while that answer is still on its way.
  - **Solution:** A price that the user types stays a hand price when the answer arrives. A hand price must be 0 or more.
- **Totals card**: a card on the right shows the subtotal, the discounts, one row for each tax and the total.
  - **Difficulty:** The totals on the screen must be equal to the totals that the Rust backend saves, while the user types.
  - **Solution:** The Rust backend calculates the totals of the unsaved order after each change. The page drops all answers except the newest one.
- **"Show cost" switch**: this switch shows the unit cost, the margin of each line and the total cost and margin.
  - **Difficulty:** Cost is for the manager only, but the app has no user roles.
  - **Solution:** The switch only changes the view. The app does not save it.
- **"Reset prices"**: this button copies the current prices into the lines again.
  - **Difficulty:** Prices must not change after work starts. A service can also have a newer version than the version on the line.
  - **Solution:** The Rust backend refuses a reset when the order is not "En attente". A reset also moves each service line to the newest published version.
- **"Print quote" and "Print invoice"**: these buttons print a customer document with the shop header, the lines and the taxes.
  - **Difficulty:** The document must never show cost or internal notes. It must also never show a $0 price before the totals arrive.
  - **Solution:** A separate print layout shows only customer data. The print buttons stay off until the totals of a valid order arrive, and while a save runs.
- **"Shop details…" dialog**: this dialog sets the shop name and address for the printed header.
  - **Difficulty:** The app has no settings page.
  - **Solution:** A "Shop details…" button on the order page opens the dialog. The app keeps the details in their own database table.
- **Notes card**: a card above the Contents holds the internal notes and the receipt notes.
  - **Difficulty:** Receipt notes go to the customer, but internal notes must never print.
  - **Solution:** The two notes are separate fields. Only the receipt notes go to the print layout.
- **"No published version" Banner**: an order from an appointment shows "This service has no published version." when the app could not add a service line.
  - **Difficulty:** Such an order has no lines, and the user must know the cause.
  - **Solution:** The Banner shows only when an appointment with a service made the order and the order has no lines.
- **Read-only "Fini" order**: the user cannot change a saved "Fini" order.
  - **Difficulty:** A "Fini" order keeps its stock for good. A later change can make the stock counts wrong.
  - **Solution:** The page locks all fields when the saved status is "Fini". A "Mark as Fini?" dialog shows before a save with "Fini".
- **Stock for lines**: see [Stock and kits on service orders](#stock-and-kits-on-service-orders).
- **Frozen prices and taxes**: see [Prices: calculated, manual and frozen](#prices-calculated-manual-and-frozen).
- **"Reorder" on lines**: see [Reorder calculation and "Reorder" on order lines](#reorder-calculation-and-reorder-on-order-lines).
- **"New item…"**: see [New item from an order line](#new-item-from-an-order-line).
- **Orders from appointments**: see [Appointments make service orders](#appointments-make-service-orders).

#### Services list

This page shows all services, with their state, price and version.

- **Service list with state tabs**: the tabs "All", "Draft", "Published" and "Archived" filter the list, and each row shows category, duration, price, version and status.
  - **Difficulty:** The "All" tab must not show archived services. The "Published" tab must also show each published service with unpublished changes.
  - **Solution:** One filter rule on the page decides which tab shows which state. The Rust backend calculates the state of each service, and the page only reads it.
- **State pills and "Unpublished changes"**: a colored label shows the state of each service: "Draft" (light gray), "Published" (green) or "Archived" (dark gray).
  - **Difficulty:** A published service can have changes that are not published yet. The team wanted to show this state without a fourth pill.
  - **Solution:** This state has no pill. The row shows the amber text "Unpublished changes" in place of the pill.
- **Publish and restore from the list**: the action button of a row opens the Publish dialog or restores an archived service.
  - **Difficulty:** A publish from the list must use the same checks as a publish from the service page.
  - **Solution:** Both pages use the same Publish dialog. The Rust command `publish_service` (publishes one service) does the checks and refuses a service that breaks a rule.
- **Fuzzy search**: see [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts).
- **Service versions**: see [Service versions](#service-versions).

#### Service detail

This page shows one service, and lets the user make, change, publish and archive it.

- **View and edit modes**: a draft opens in edit mode, and a published or archived service opens in view mode.
  - **Difficulty:** A new service starts on the page "new". If the publish of a new service fails, a second try can make a second draft.
  - **Solution:** The page first saves the new service and moves to the page of its own id. Then the page publishes the service.
- **Contents with calculated price and duration**: the Contents table lists the labour, items and assemblies of the service, each with a quantity.
  - **Difficulty:** The price and duration depend on the current inventory prices. An assembly can have a calculated price and no fixed price.
  - **Solution:** The Rust backend calculates the price and the duration. The pickers show only records that are not archived, and an assembly line uses its effective price.
- **Price panel**: the Price panel shows the totals, the calculated price, the duration and an optional manual price.
  - **Difficulty:** The user must see which price the customer pays now and which price the customer pays after the next publish.
  - **Solution:** The team uses fixed words: "Calculated price", "New price" for the price that is not published yet, and "Current price" for the published one. "New price" is above "Current price".
- **Publish dialog**: the Publish dialog shows the new price and the current price before the publish starts.
  - **Difficulty:** A service needs a name and 1 or more labour lines before a publish. The screen and the Rust backend must use the same rules.
  - **Solution:** The Publish button is off until the rules are true. The Rust backend also refuses a service that breaks them.
- **Version history with restore**: the version line under the title opens a list of versions, and a restore copies one version into the working copy.
  - **Difficulty:** A version keeps only its final price. A restore must not lose this price.
  - **Solution:** A restore always sets the final price of the version as the manual price. The page stays open, so the version list stays open and shows the result.
- **Internal notes saved alone**: the Internal notes field saves when the user leaves it, in all modes, and shows a green "Saved" text.
  - **Difficulty:** Internal notes are for the team only. They must not make unpublished changes or go into a version.
  - **Solution:** A separate command, `update_service_notes` (saves notes only), saves them. The notes are a column of the working copy only.
- **Delete a draft**: the user can delete a draft that was never published.
  - **Difficulty:** Versions and appointments can use a service. A delete of such a service breaks them.
  - **Solution:** The Rust command `delete_draft_service` (deletes a draft) refuses all services except a draft with no versions. A draft with versions shows "Archive" in place of "Delete".
- **Service versions**: see [Service versions](#service-versions).
- **Archive and restore**: see [Archive and restore](#archive-and-restore).
- **Services sent to the web portal**: see [Services push to the web](#services-push-to-the-web).

#### Inventory list

This page shows all things that the shop stocks or sells, in one table.

- **One list of 4 types**: the table shows items, boxes, labour and assemblies, with a tab and a count for each type.
  - **Difficulty:** The 4 types come from 4 database tables with different fields. One table on the screen must show them all with the same columns.
  - **Solution:** The page changes each record into one common row shape (`toRow` builds rows). An assembly row shows its effective price.
- **"Low stock only" switch**: the switch shows only the rows at or below their "Low stock at" value, and all rows below zero.
  - **Difficulty:** Many records have no "Low stock at" value. A record below zero must still show, because the shop owes stock.
  - **Solution:** One rule marks a row below zero first and a row at or below its value second. A row without a value is never low, but it can be below zero.
- **Row opens its edit page**: a click on a row, or Enter, opens the edit page of that record.
  - **Difficulty:** The old table showed a database ID column, and users did not need it. After a Delete, the user also needs to know that the delete worked.
  - **Solution:** The table no longer has the ID column. After a Delete, the list gets the address flag `?deleted=<type>` and shows "Item deleted." or a similar notice.
- **Fuzzy search**: see [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts).
- **Tags filter and tag pills**: see [Tags](#tags).
- **"Show archived" and restore**: see [Archive and restore](#archive-and-restore).

#### Inventory create

This page makes a new item, box, labour record or assembly.

- **Create form per type**: one form makes all 4 types, and a Type select changes the fields that the form shows.
  - **Difficulty:** A user can change the type after they type some values. These values must not disappear.
  - **Solution:** The form keeps all typed values and only changes which fields show. An unknown or missing type in the page address gives the item form.
- **Field checks**: the form needs a name and an SKU, accepts money with at most 2 decimals, and accepts whole numbers for counts. For invalid number text, see [Safe forms: unsaved changes and late answers](#safe-forms-unsaved-changes-and-late-answers).
- **Save with tags**: "Create" saves the new record first and then gives it its tags.
  - **Difficulty:** The tags need the id of the new record. The standard create commands for items, boxes and labour do not return this id.
  - **Solution:** A Rust command finds the new id from the SKU (`inventory_id_by_sku`, id lookup by SKU). If the tags fail, the edit page shows a separate message, because the record exists.
- **SKU check**: see [SKU uniqueness across inventory types](#sku-uniqueness-across-inventory-types).
- **Calculated assembly price**: see [Prices: calculated, manual and frozen](#prices-calculated-manual-and-frozen).

#### Inventory edit

This page shows one item, box, labour record or assembly and lets the user change it.

- **Edit with save states**: "Save" and "Cancel" become active only when the user makes a real change.
  - **Difficulty:** A different order of assembly lines, or empty fields of other types, made the page show a change when there was none.
  - **Solution:** The page compares only the fields that the type saves, with the lines sorted by item. Text that is not a number counts as a change, so "Cancel" can discard it.
- **Type change**: an item, box or assembly can become one of the other two types. Labour cannot change type.
  - **Difficulty:** Other records link to the old record, for example tags, vendor links and orders. After the change, these links point to the wrong table.
  - **Solution:** The change is possible only when the stock is 0 and nothing uses the record. The Rust backend moves the tags, moves vendor links between item and box, and drops vendor links for an assembly.
- **"Used in" Banner**: a message such as "Used in 2 services and 3 service orders." shows at the top of the page.
  - **Difficulty:** A change to a record can change services and orders that use it. The user must see this before they save.
  - **Solution:** A Rust command counts all uses of the record (`read_inventory_usage`, usage count reader). The page shows the counts of services and service orders in an info Banner.
- **Box contents**: a box holds one item ("Item inside") and a count ("Items per box").
  - **Difficulty:** The item inside a new box must be an active item, not an archived item.
  - **Solution:** The picker shows only active items, and the Rust backend refuses an archived item inside a new box. An existing box keeps its archived item.
- **Low stock threshold**: an item, box or assembly can have an optional "Low stock at" value.
  - **Difficulty:** Optional fields must not look wrong when they are empty.
  - **Solution:** The team made a rule: an empty optional field never shows an error. A typed value must be a whole number, 0 or more.
- **Assembly contents and price panel**: an assembly lists its items with quantities, and a price panel shows its calculated price, item cost and manual price.
  - **Difficulty:** The kits in stock and the kits on open service orders contain the current items. A change to the item list makes these kits wrong.
  - **Solution:** The page locks the item list while kit stock is more than 0 or an "En cours" order holds a kit. A Banner tells the user, for example "Unbuild all kits to change the items.".
- **Build and unbuild kits**: "Build" takes the items of N kits from stock and adds N kits, and "Unbuild" does the opposite.
  - **Difficulty:** Stock can change between the time the page reads it and the click.
  - **Solution:** The Rust backend checks the stock again and refuses a move that does not fit. The page then reads the stock again, and the buttons stay off while the form holds unsaved changes.
- **Archive, restore and delete**: see [Archive and restore](#archive-and-restore).
- **Vendors card**: see [Vendor links and receiving](#vendor-links-and-receiving).
- **Tags field**: see [Tags](#tags).
- **SKU check**: see [SKU uniqueness across inventory types](#sku-uniqueness-across-inventory-types).

#### Purchase orders list

This page shows all purchase orders (POs), which are orders of items and boxes from one vendor.

- **Order list with status tabs**: the list shows the tabs "All", "Pending", "In Transit" and "Finished", each with the number of orders in it.
  - **Difficulty:** The status names are data in the `po_status` table (list of statuses), not fixed text in the code.
  - **Solution:** The page makes one tab for each row of the `po_status` table and puts it after "All".
- **View switch "Orders | To reorder"**: two buttons at the top change between the order list and the reorder list, and each button shows a count.
  - **Difficulty:** Each view loads only its own data, but the switch must show the counts of both views.
  - **Solution:** Each view also reads the count of the other view. A count shows only after the view loads it.
- **New purchase order**: the button "New purchase order" opens an empty order that is not saved yet.
  - **Difficulty:** A user can open a new order and then leave the page. This must not leave an empty order in the database.
  - **Solution:** The page address `/purchase-orders/temp-<uuid>` marks a draft. The app writes nothing to the database until the user clicks "Create".
- **Fuzzy search**: see [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts).

#### Purchase order detail

This page shows one purchase order, lets the user change it, and records the items that arrive.

- **Order number**: a new order gets the next number in the form "PO-<year>-NNN", for example "PO-2026-004".
  - **Difficulty:** Numbers start again at 001 each year. Some old orders have an id without a number.
  - **Solution:** The function `nextOrderIdFrom` (finds next number) takes the highest number of the current year and adds 1. It ignores other years and ids without a number.
- **Vendor-aware line picker**: when the user adds a line, the picker shows the items of the order vendor first ("From <vendor>"), then "Other items".
  - **Difficulty:** A PO has one vendor, but one item can have links to several vendors.
  - **Solution:** The picker groups items by their links to the vendor of the order. A picked line takes the cost of that vendor link as its first value.
- **Line cost**: each line of a PO has its own unit cost, with at most 2 decimals.
  - **Difficulty:** Some old orders have costs with more than 2 decimals. A new cost must have at most 2.
  - **Solution:** An old cost stays valid while the user does not change it. For invalid text in a cost field, see [Safe forms: unsaved changes and late answers](#safe-forms-unsaved-changes-and-late-answers).
- **Statuses and lock**: the user changes a PO from "Pending" to "In Transit", but only a receipt sets "Finished".
  - **Difficulty:** A receipt adds stock. A later change to a finished order makes the stock numbers wrong.
  - **Solution:** The status list does not offer "Finished", and the page shows a finished order as read-only. The Rust backend also refuses any change to a finished order.
- **Receive check**: for each line, the user types the received quantity and ticks "Counted", and "Confirm receipt" adds the stock and finishes the order.
  - **Difficulty:** The order can change between the time the page reads it and the time the user confirms. An order with no lines has nothing to receive.
  - **Solution:** The counts stay on the page until the confirmation, and the Rust backend refuses an order with no lines. After a refusal, the page loads the order again and keeps the counts.
- **Differences table**: a finished order lists each line with too few or too many units, for example "8 of 10 received".
  - **Difficulty:** Old finished orders have no received quantities, because they existed before the receive check.
  - **Solution:** The page skips lines without a received quantity, so it shows no table for these old orders.
- **Differences as PDF and CSV**: the user saves the differences as a PDF (through the print dialog) or as a CSV file.
  - **Difficulty:** A spreadsheet runs a cell that starts with "=", "+", "-" or "@" as a formula. A long table must print on all pages.
  - **Solution:** The export puts a quote in front of such text cells, so they stay text. A print style sheet lets long tables continue on the next pages.
- **Printing and file export**: see [Printing and file export](#printing-and-file-export).
- **Vendor links and receiving**: see [Vendor links and receiving](#vendor-links-and-receiving).
- **New item from an order line**: see [New item from an order line](#new-item-from-an-order-line).

#### Reorder list

This page (view "To reorder") lists the items and boxes to order and makes purchase orders from them.

- **Rows by reason**: each row has a reason, "Needed for SO's" (stock below zero for service orders) or "Low stock".
  - **Difficulty:** A kit with stock below zero needs its parts, not a new kit.
  - **Solution:** A kit below zero gets no row. Its need goes to the row of each part item.
- **Groups by vendor with "Create PO"**: "Create PO" makes one "Pending" PO named "Reorder <vendor>" from the checked rows of one vendor group.
  - **Difficulty:** Some rows have no vendor link, and some rows have links to several vendors.
  - **Solution:** Each row has a vendor select that starts with the preferred vendor. Rows without a link go to a "No vendor" group, where "Create PO" asks for a vendor in a dialog.
- **Editable suggested quantity**: the "Qty" field of each row starts with the suggested quantity, and rows that need an order start checked.
  - **Difficulty:** The page must keep the check mark and quantity of each row, but it must save nothing before "Create PO".
  - **Solution:** The page keeps this state in maps (key-value lists) in memory only. Each change replaces the map, so Svelte (the UI framework) updates the screen.
- **Sources popover**: an info button on a row opens a popover that shows where the numbers come from.
  - **Difficulty:** The suggested quantity is a prediction from needs and open orders. The page must explain it in a small space.
  - **Solution:** The popover lists the needs and the open POs, each with a short status ("counts", "extra", "too late"). A last line shows the calculation and the suggested quantity.
- **Reorder calculation**: see [Reorder calculation and "Reorder" on order lines](#reorder-calculation-and-reorder-on-order-lines).

#### Incoming items

This page lists the items and boxes that the team ordered from vendors and that did not arrive yet.

- **Items on the way**: the list shows each item or box of an open PO (not "Finished"), with order number, vendor, arrival, quantity and stock.
  - **Difficulty:** The team built this page while two forms of PO data existed: an old form with one item, and a new form with lines.
  - **Solution:** The page changes both forms into one list of order lines. If the app does not have the new command, the page reads the old form.
- **Arrival state tabs**: the tabs "All", "In transit", "Pending" and "Overdue" filter the list, and each tab shows its count.
  - **Difficulty:** The "Overdue" state changes each day, because it depends on the date of today.
  - **Solution:** A PO with an arrival date in the past is "Overdue". For all other POs, the PO status gives "In transit" or "Pending".
- **Fuzzy search**: see [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts).

#### Appointments

The Appointments page shows the booked appointments as a list or as a calendar, and syncs them with the web portal.

- **List view**: the list has the tabs "Upcoming", "Past" and "All", separate sort buttons for Date and Time, and a link to each service order.
  - **Difficulty:** A user can want the order by day or the order by time of day. One sort cannot give both.
  - **Solution:** The Date sort orders by date, then by time in the same day. The Time sort orders by time of day, then by date.
- **Month view**: a month grid starts each week on Sunday and shows up to 3 appointments in each day.
  - **Difficulty:** A busy day has more appointments than the day cell can hold.
  - **Solution:** The cell shows 3 entries, then a "+N more" button with the hint "See all appointments for this day in week view". A click on it opens the week view of that day.
- **Week view**: a week grid shows the full day from 00:00 to 24:00, and the height of each entry follows its duration.
  - **Difficulty:** Two appointments in the same day column can overlap in time.
  - **Solution:** The function `lanes` (places overlapping entries) gives each entry a lane, so overlapping entries show side by side. The fixed grid shows the whole day without scrolling.
- **Appointment popover**: a click on a calendar entry opens a popover with the number, time range, customer, contact, service and "Open service order →".
  - **Difficulty:** The popover and the delete dialog show the same details. Two copies of this layout can become different.
  - **Solution:** One shared component `AppointmentDetails` (shared details block) gives the details to both. The popover closes when the page scrolls, because its position comes from the clicked entry.
- **Delete an appointment**: the "Delete" button opens a dialog with the appointment details and "This can't be undone.", but the service order stays.
  - **Difficulty:** The service order of the appointment can already hold stock and customer data.
  - **Solution:** The Delete action deletes only the appointment row. The service order stays with its own customer and lines.
- **Remember view and period**: the page reopens the last view, and a service order links back to its calendar view and period.
  - **Difficulty:** Browser storage can be missing or blocked.
  - **Solution:** The page puts each storage read and write in a `try` block (catches the error), so the page still works. The service order link puts the view and the date in the address, and "Back to appointments" uses them.
- **Sync toolbar and Banners**: the toolbar shows "Last sync", Refresh, and a Banner for a sync error or for a missing web setup.
  - **Difficulty:** A web portal failure must not stop the local page.
  - **Solution:** The sync command fails only on a local database error, and it returns a web error as part of its status. A sync request during a running sync starts one more sync after it.
- **Web connection dialog**: "Web connection…" opens a dialog with the web address, the key, "Test connection" and "Save".
  - **Difficulty:** A new address or key can point to a different web database. The old sync data then does not apply.
  - **Solution:** "Save" with a changed address or key clears the "sent" marks, the sync cursor and the links to web appointments. "Test connection" calls the web route `/api/desktop/ping` (connection test route).
- **Appointments make service orders**: see [Appointments make service orders](#appointments-make-service-orders).
- **Appointments pull from the web**: see [Appointments pull from the web](#appointments-pull-from-the-web).
- **Search in the list**: see [Fuzzy search with search-aware tab counts](#fuzzy-search-with-search-aware-tab-counts).

### Web portal

#### Booking

Customers use the page "Book an appointment" to ask for an appointment for a service, without an account.

- **Service picker with duration and price**: the customer picks one service card, for example "1 h · $165.00".
  - **Difficulty:** The services come from the desktop app, and staff can hide a service from customers.
  - **Solution:** The public service list (`GET /services`, customer service list) gives only the services that are available.
- **Day and time with taken times**: the customer picks a day and a time, and the page shows the times that are already taken.
  - **Difficulty:** The day of the customer is in the local time zone, but the server keeps times in UTC.
  - **Solution:** The function `dayBounds` (local day limits) sends the start and the end of the local day to the server. The function `isSlotTaken` (time overlap check) uses the overlap rule of the server.
- **Customer details**: the customer types a name, an email and an optional phone number.
  - **Difficulty:** Customers have no account, but staff and the desktop app must know who booked.
  - **Solution:** The email identifies the customer. A new request with a known email updates the name and the phone number of that customer.
- **Request and confirmation**: "Send my request" sends the request, and the page shows the appointment number (RDV-…) with "Copy", "Book another" and "Track this request".
  - **Difficulty:** The tracking page needs the number and the email again.
  - **Solution:** "Track this request" puts the number in the address. The email stays only in memory (`tracking_prefill`, shared form values), so the address does not show it.
- **Server checks on booking**: the server refuses a request for a time in the past, a hidden service or a time that is already taken.
  - **Difficulty:** The times on the screen can be old when the customer sends the request.
  - **Solution:** The server checks again in one database transaction and gives each refusal a kind, so the page shows a clear message. After a refusal for a taken time, the page loads the taken times again.

#### Tracking

Customers use the page "Track my appointment" to find their request, see its status and cancel it.

- **Find a request**: the customer types the appointment number and the email, and clicks "Find".
  - **Difficulty:** A person who knows only the number must not see the request.
  - **Solution:** The server finds the request only when the number and the email match. The page sends them in the request body, so server logs do not show the email.
- **Status card**: the card shows the number, the date, the status (pending, approved, rejected or cancelled) and one sentence about the status.
  - **Difficulty:** A customer with a rejected request must know why.
  - **Solution:** Staff can type a reason when they reject a request. The card shows "Reason:" with this text.
- **Cancel**: "Cancel appointment" cancels a pending or approved request before it starts, after the customer accepts the cancel in a dialog.
  - **Difficulty:** The page and the server must use the same rule, and a staff decision can come at the same time.
  - **Solution:** The function `isCancellable` (cancel rule check) copies the server rule, so the button shows only when the rule permits the cancel. The server locks the request during the cancel.
- **Local times**: see [Times in UTC, shown in local time](#times-in-utc-shown-in-local-time).

#### Staff login

Staff use this page to log in to the staff part of the web portal (any `/staff` address).

- **Log in with a session**: see [Staff session and role checks](#staff-session-and-role-checks).
- **First administrator from the command line**: the tool `create_admin` (first account tool) makes the first administrator account.
  - **Difficulty:** Nobody can log in to make the first account.
  - **Solution:** A developer runs `create_admin` with a username. The tool asks for the password two times and does not show it.

#### Staff appointments

Staff use the page "Appointments" to approve or reject the requests of customers.

- **Requests with status filter**: the page lists appointment cards, and filter chips show one status or "All".
  - **Difficulty:** One list holds requests in four statuses, and staff must see the new requests first.
  - **Solution:** The filter starts on "Pending". When the filter changes quickly, the page keeps only the answer of the newest load.
- **Approve**: "Approve" accepts a pending request.
  - **Difficulty:** Two staff members can approve two overlapping requests for the same service at the same time.
  - **Solution:** The server locks the request and its service during the approval. Then it refuses the approval when an approved appointment of that service overlaps.
- **Reject with a reason**: "Reject" opens a dialog with the field "Reason (optional)".
  - **Difficulty:** The customer must see why staff refused the request.
  - **Solution:** The server keeps the reason with the request, and the Tracking page shows it. The server ignores an empty reason.
- **Local times**: see [Times in UTC, shown in local time](#times-in-utc-shown-in-local-time).

#### Staff accounts

Administrators use the page "Staff" to manage the accounts of staff members.

- **Account list**: the page lists all staff accounts with the username, the role and the "Active" switch. For the administrator check, see [Staff session and role checks](#staff-session-and-role-checks).
- **Create an account**: "New account" opens a dialog for the username, the password and the role.
  - **Difficulty:** The database must not keep passwords as clear text.
  - **Solution:** The server keeps only an Argon2 hash of the password. It also refuses an empty username, a used username and a short password.
- **Change role and deactivate**: the "Role" list and the "Active" switch change one account.
  - **Difficulty:** An administrator can change their own role or deactivate their own account, and leave no administrator.
  - **Solution:** The page disables these controls on the own account, and the server refuses this change. A deactivated account loses all its sessions.

#### Staff services

Administrators use the page "Services" to see the services from the desktop app and to show or hide them for booking.

- **Read-only service list**: the page lists each service with its category, duration, price and version number.
  - **Difficulty:** If two applications change the same services, their data can become different.
  - **Solution:** The desktop app owns the services and sends them to the web portal. The team deleted the web pages that create and edit services.
- **"Available" switch**: the switch shows or hides a published service on the booking page.
  - **Difficulty:** A new publish from the desktop app must not show a service again after staff hid it.
  - **Solution:** A new service becomes available at its first publish. A known service stays available only when it was available and is still published.

## Chapter 2: Features across several pages

### Desktop app

#### Login session and page guard (desktop)

Every desktop page except Login and Register needs a logged-in user, and "Log out" in the side menu ends the session.

Pages: Login, Register, App shell and side menu, all other desktop pages.

**Difficulty:** After "Log out", the "Back" button can show a page again without a logged-in user.

**Solution:** The app does the login check again on each page change. The session stays in memory only.

#### Design system and shared components

All desktop pages use one set of design tokens and shared parts, for example Page header, Banner and dialog.

Pages: all desktop pages.

**Difficulty:** The old code had 25 hard-coded colors and 25 style variables. So each page looked different.

**Solution:** The team made a design system in Figma (a design tool) first. Then the code changed to 148 tokens and shared style files.

#### Fuzzy search with search-aware tab counts

The search box of a list finds rows with typos, accents or a different word order, and the tabs count only matching rows.

Pages: Service orders list, Services list, Inventory list, Purchase orders list, Incoming items, Appointments.

**Difficulty:** Typo tolerance on short words finds too many wrong rows. The numbers on the tabs must also count only the matching rows.

**Solution:** Only words of 4 or more letters without digits accept typos: 1 typo, or 2 typos from 8 letters. The tab counts use only the matching rows.

#### Stock and kits on service orders

Service orders in "En cours" or "Fini" take stock: items for item lines, and kits for assembly lines.

Pages: Service order edit, Service orders list, Inventory list.

**Difficulty:** The old code calculated the stock of an order from the current recipe of the assembly. So a return could give back other items than the order took.

**Solution:** Each line now remembers the items or kits that it took, and only the difference moves. A migration converts old lines to built kits.

#### Prices: calculated, manual and frozen

Assemblies and services use a calculated price unless the user sets a manual price, and order lines freeze their price when the user adds them.

Pages: Service order edit, Service detail, Inventory create, Inventory edit.

**Difficulty:** Prices change over time, but an old quote must keep its prices. Tax on a service line is difficult because its parts can have different tax classes.

**Solution:** Each line saves its price, cost and discount when the user adds it. The app splits a service line over its parts by price share and calculates tax per tax class.

#### Service versions

"Publish" saves the working copy of a service as a numbered version, and appointments and service orders point to a version.

Pages: Services list, Service detail, Service order edit, Appointments.

**Difficulty:** A new price must not change existing bookings. The app must also find the unpublished changes of the working copy.

**Solution:** The working copy and its versions are rows in one table. The Rust backend compares the working copy with the newest version and shows "Unpublished changes".

#### Archive and restore

Users archive service orders, services and inventory records in place of a delete, and restore them later.

Pages: Service orders list, Service order edit, Services list, Service detail, Inventory list, Inventory edit.

**Difficulty:** Orders and versions still link to archived records. An archived assembly can also still have kits in stock.

**Solution:** Archived records stay in the database, but lists and pickers hide them. The user chooses to unbuild or discard the kits, and a real delete works only when nothing uses the record.

#### Vendor links and receiving

Items and boxes have several vendor links with cost, vendor SKU and preferred vendor, and a purchase order receipt adds stock.

Pages: Inventory create, Inventory edit, Purchase order detail.

**Difficulty:** The old database had only one vendor for each item. A receipt must also not change the item costs.

**Solution:** New link tables hold the vendor list, and a migration moves the old vendor column into them. A receipt changes only the stock, never a cost.

#### Reorder calculation and "Reorder" on order lines

The app calculates the items to buy and the suggested quantities, and service order lines show "Reorder" when stock is missing.

Pages: Reorder list, Service order edit.

**Difficulty:** An open purchase order helps only when it arrives before the date of need.

**Solution:** The needed-by date is the appointment date, else the due date minus 2 days, else today. Only purchase orders with an expected date before that date count.

#### New item from an order line

"New item…" on a service order or a purchase order creates a missing inventory record and adds it as a line.

Pages: Service order edit, Purchase order detail.

**Difficulty:** The record, its vendor link and the new line must come in one step, with the same rules as the inventory form.

**Solution:** One Rust command does all steps in one transaction. It uses the same SKU rules as the inventory form.

#### Tags

Users add free tags to items, boxes, labour and assemblies, and then filter the inventory list by tag.

Pages: Inventory list, Inventory create, Inventory edit.

**Difficulty:** The app has no screen to manage tags. So it must prevent duplicate tags and unused tags by itself.

**Solution:** Tag names ignore case and spaces at the ends. "Save" creates new tags and deletes tags that no record uses.

#### SKU uniqueness across inventory types

Each SKU belongs to only one record across items, boxes, labour and assemblies.

Pages: Inventory create, Inventory edit, "New item…" dialog.

**Difficulty:** The 4 types are in 4 different tables. The generic table commands do not check the SKU.

**Solution:** The forms and the new Rust commands check the SKU before "Save". The check ignores case and spaces at the ends.

#### Generic table commands and typed data

A Rust macro (a code generator) gives each table 5 standard commands, and the Rust data types also generate the TypeScript types of the frontend.

Pages: all desktop pages (behind the screen).

**Difficulty:** Junction tables had no `id` column, so the macro could not use them. Generic writes could also skip business rules.

**Solution:** A migration gives each junction table an `id` column. The team deleted the generic write and delete commands where business rules apply.

#### Appointments make service orders

Each approved appointment gets one service order when the Appointments page opens.

Pages: Appointments, Service orders list, Service order edit.

**Difficulty:** The app must never make a second order for an appointment, also after the user archives or deletes the order.

**Solution:** The database lets each appointment link to only one service order. The new order has status "En attente" and one line with the published service version.

#### Printing and file export

Users print a page with the system print dialog (also "Save as PDF") and save text files with a "Save as" dialog.

Pages: Service order edit, Purchase order detail.

**Difficulty:** The macOS webview ignores the normal print call. The frontend also must not write files by itself.

**Solution:** A Rust command opens the print dialog. Another Rust command opens the "Save as" dialog and writes the file.

#### Database migrations at start

At each start, the desktop app upgrades an old local database step by step.

Pages: none directly. The upgrade runs when the desktop app starts.

**Difficulty:** Team members have old databases with real data. SQLite cannot change some columns in place.

**Solution:** A migration rebuilds such a table in one transaction. The team tests each migration on copies of a real database and runs it twice to show no change.

#### Test data for a new database

A new database loads test data with one record for each state of services, appointments, orders, kits and low stock.

Pages: all desktop pages (on a new database).

**Difficulty:** The test data must load only on a new database. Its order lines also need the frozen prices that a migration gives to old lines.

**Solution:** The first test row has a fixed id, so the load stops on a database that already has data. The data loads after the migrations, and then the app fills the missing line prices. A better start check is planned (Jira bug SS-278).

#### Safe forms: unsaved changes and late answers

"Save" and "Cancel" follow the real changes of a form, and a slow server answer cannot replace a newer answer.

Pages: Service order edit, Purchase order detail, Inventory create, Inventory edit, Service orders list.

**Difficulty:** On Linux, WebKitGTK reads invalid text in number and date fields as empty. Answers of 2 requests can also arrive in the wrong order.

**Solution:** The form asks the field if its text is valid. Each request gets a token, and the page keeps only the answer of the newest token.

### Web portal

#### Staff session and role checks

Each `/staff` page needs a staff session of 12 hours, and the requests for staff accounts and service changes also need the administrator role.

Pages: Staff login, Staff appointments, Staff accounts, Staff services.

**Difficulty:** A person can send a request directly to the server and skip the checks of the pages. The login page must also not show for a short time during the session check.

**Solution:** The server reads the session cookie `soteria_session` (login token cookie) on each request and checks the role of the account. The portal shows nothing until its first session check ends, and scripts cannot read the cookie.

#### Page addresses and access by role

One router (address-to-page switch) shows the page for each address, and the menu shows "Staff" and "Services" only to administrators.

Pages: Booking, Tracking, Staff login, Staff appointments, Staff accounts, Staff services.

**Difficulty:** The "Back" button and a page reload must show the page of the address. An internal user can also type the address of an administrator page.

**Solution:** The router keeps each page change in the browser history and opens Booking for an unknown address. An internal user who opens `/staff/accounts` or `/staff/services` gets the Staff appointments page.

#### Shared error format of the web API

All requests of the web pages get errors in one form, with an error kind and a message that the page shows to the user.

Pages: Booking, Tracking, Staff login, Staff appointments, Staff accounts, Staff services.

**Difficulty:** Each page must show a clear message for each error, also when the server is not available. Some pages must also do an action for one error kind.

**Solution:** The server sends `code` (error kind), `message` and, for a time conflict, `conflict` (conflict kind). The function `apiRequest` (calls the server) shows the login page again after the kind "unauthenticated", and Booking uses the conflict kind "slotTaken".

#### Times in UTC, shown in local time

The server keeps and sends all times in UTC, and each page shows them in the local time zone of the browser.

Pages: Booking, Tracking, Staff appointments, Staff accounts.

**Difficulty:** Customers, staff and the server can be in different time zones. A time must show the same moment on each page.

**Solution:** The server sends each time as an ISO date in UTC. Shared format functions, for example `formatDateTime` (date and time text), show it in the local time zone and date style.

#### Generated TypeScript types of the web API

The Rust data types of the web server generate the TypeScript types that the web pages use for requests and answers.

Pages: all web pages (behind the screen).

**Difficulty:** The Rust server and the Svelte pages must use the same fields for each request and answer. Two copies that people write by hand can become different.

**Solution:** The tool ts-rs (Rust-to-TypeScript generator) writes one TypeScript file for each API type when `cargo test` runs. The desktop app uses the same tool for its own types, see [Generic table commands and typed data](#generic-table-commands-and-typed-data).

### Both apps

#### Services push to the web

Publish, archive and restore of a service send the service to the web portal.

Pages: Service detail, Services list, Booking, Staff services.

**Difficulty:** The web portal can be down. Publish must never fail because of it.

**Solution:** The desktop app saves the change locally first and sends it in the background. A "not sent" mark makes each later sync send it again.

#### Appointments pull from the web

The desktop app copies approved, rejected and cancelled web appointments and their customers into its local database.

Pages: Appointments ("Web connection…"), Service orders list, Staff appointments.

**Difficulty:** The desktop app must get only the changes since the last sync. A cancelled appointment must also undo the local work.

**Solution:** The desktop app keeps a sync cursor and asks only for later changes. A cancel archives the waiting service order of that appointment.

## Glossary

- **administrator**: a staff role on the web portal that can also manage staff accounts and services.
- **archive**: to hide a record from lists and pickers without a delete. "Restore" shows it again.
- **Argon2 hash**: a one-way hash of a password with a salt, so the database never keeps the clear password.
- **assembly**: a recipe of items with quantities. One built assembly is a kit.
- **Banner**: a message bar at the top of a page, for an error, an info or a success.
- **box**: a pack that holds a fixed count of one item.
- **calculated price**: the sum of the line prices of an assembly or a service.
- **cargo test**: the command that runs the Rust tests of a Rust project.
- **CSV**: a text table that spreadsheets can open.
- **design token**: a named color, size or font that all pages use.
- **dialog**: a pop-up window that asks the user to choose or to type.
- **draft**: a service that is not published yet.
- **effective price**: the manual price of an assembly, or its calculated price when it has no manual price.
- **En attente, En cours, Fini**: the service order statuses "waiting", "in progress" and "finished".
- **error kind**: a short code in an error answer of the web server, for example "unauthenticated" or "slotTaken".
- **frontend**: the part of the desktop app that shows the pages.
- **frozen price**: a price that a line saves when the user adds it, and that does not change later.
- **hand price**: a unit price that the user types on a service order line in place of the current price.
- **hash**: a fixed fingerprint of a text. Nobody can turn a hash back into the text.
- **internal user**: a staff role on the web portal that reviews appointment requests, but cannot manage staff accounts or services.
- **ISO date**: a standard text form of a date and time, for example "2026-12-11T09:30:00Z".
- **junction table**: a table that links 2 other tables.
- **kit**: one built assembly in stock. "Build" and "Unbuild" change the number of kits.
- **labour**: a work task with a price and a duration.
- **lane**: the side-by-side column that one overlapping entry gets in the week view.
- **manual price**: a price that the user types for an assembly or a service in place of the calculated price.
- **migration**: an automatic upgrade of an old database when the desktop app starts.
- **picker**: a list in which the user chooses one record to add.
- **popover**: a small panel that opens next to a clicked button or entry.
- **publish**: the action that makes the working copy of a service the new version for customers.
- **purchase order (PO)**: an order of items and boxes from one vendor.
- **router**: the code that shows the page for each address in the web portal.
- **Rust backend**: the part of the desktop app that runs on the computer and works with the database.
- **salt**: random data that the app adds to a password before the hash.
- **server (web)**: the Rust part of the web portal that works with its database and answers the requests of the pages.
- **service order**: a work job of the shop for a customer.
- **session cookie**: a small browser value that keeps a staff member logged in.
- **SKU**: the stock code of one inventory record.
- **SQLite**: the database engine that keeps the local data of the desktop app.
- **Svelte**: the framework of the pages of the desktop app and the web portal.
- **sync cursor**: the web time of the last sync. The next sync asks only for later changes.
- **sync**: the exchange of services and appointments between the desktop app and the web portal.
- **tax class**: a named tax rate that an inventory record uses.
- **token**: a request counter. The page uses it to ignore answers that arrive late.
- **transaction**: a group of database steps that all happen, or none happen.
- **ts-rs**: a tool that writes TypeScript types from Rust data types.
- **TypeScript**: the programming language of the pages of the desktop app and the web portal.
- **UTC**: world standard time, the same for all time zones.
- **vendor link**: the link of an item or box to a vendor, with cost, vendor SKU and a preferred flag.
- **version**: a frozen, numbered copy of a service that a publish makes.
- **WebKitGTK**: the webview of the desktop app on Linux.
- **webview**: the browser inside the desktop app that shows its pages.
- **working copy**: the editable form of a service before a publish.
