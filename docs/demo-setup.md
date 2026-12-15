# Demo setup: desktop app and web portal

This guide prepares a live demo of Soteria. In the demo, services published on the desktop app show on the web portal, a customer books one, staff approve it, and the booking comes back to the desktop as an appointment with a service order.

Do the steps in order. Each step has a **Check**. Do not go to the next step until its check passes.

Time: about 30 minutes the first time, 10 minutes after that.

## 1. Prerequisites

Install:

| Tool | Use | Check |
| --- | --- | --- |
| [Git](https://git-scm.com) | Get the code | `git --version` |
| [moon](https://moonrepo.dev/docs/install) | Run project tasks | `moon --version` |
| [Deno](https://deno.com) | Desktop and web frontends | `deno --version` |
| [Rust](https://rustup.rs) | Desktop and web backends | `cargo --version` |
| [Docker](https://docs.docker.com/get-docker/) with Compose | Web database (Postgres) | `docker compose version` |
| [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) | Desktop window | see the Tauri page for your system |

On Linux, your user must be in the `docker` group (log out and in again after you add it). On NixOS, set `virtualisation.docker.enable = true;` and add `"docker"` to the `extraGroups` of your user, then rebuild.

**Check:** each command in the table prints a version.

## 2. Get the code

```bash
git clone git@github.com:Soteria-PKI/Soteria.git
cd Soteria
git checkout dev
git pull
```

**Check:** `git log --oneline -1` shows the newest commit of `dev`.

## 3. Make the `.env` file

The web backend, its database and its tools read `.env` at the root of the repository. Git ignores this file. Never commit it.

```bash
cp .env.example .env
```

Open `.env` and set:

- `POSTGRES_DB`, `POSTGRES_USER`, `POSTGRES_PASSWORD`: for example `soteria`, `soteria` and a password of your choice.
- `POSTGRES_URL` and `DATABASE_URL`: `postgres://<user>:<password>@localhost:5432/<database>` with the same 3 values.
- `DESKTOP_API_KEY`: a long random value, for example the output of `openssl rand -hex 24`. The desktop app sends this key to the web portal. You type it in step 9.
- `SESSION_COOKIE_SECURE=false` (the demo uses `http://localhost`).

**Check:** `grep -c 'change_me\|database_user' .env` prints `0`.

## 4. Start the web database

The demo starts with a clean web database. If you did a demo before and want to start clean, remove the old data first with `docker compose down -v` (this deletes all web data).

```bash
docker compose up -d db
```

**Check:** `docker compose ps` shows the `db` service as `running`, and this prints `accepting connections`:

```bash
docker compose exec db pg_isready
```

## 5. Start the web backend

In a new terminal, at the root of the repository:

```bash
moon run web-backend:dev
```

It applies the database migrations when it starts, then prints `listening on port 3000`. Keep this terminal open.

**Check:** in another terminal (replace `<key>` with the `DESKTOP_API_KEY` of `.env`):

```bash
curl -s -o /dev/null -w '%{http_code}\n' http://localhost:3000/api/public/services
curl -s -o /dev/null -w '%{http_code}\n' -H 'X-Api-Key: <key>' http://localhost:3000/api/desktop/ping
curl -s -o /dev/null -w '%{http_code}\n' -H 'X-Api-Key: wrong' http://localhost:3000/api/desktop/ping
```

The 3 lines print `200`, `204` and `401`.

## 6. Make the web staff account

At the root of the repository (the tool asks for the password 2 times):

```bash
moon run web-backend:create-admin -- admin
```

**Check:** the tool ends without an error. You log in with this account in step 7.

## 7. Start the web frontend

In a new terminal, at the root of the repository:

```bash
moon run web-frontend:dev
```

It prints the local address, normally `http://localhost:5173/`. Keep this terminal open.

**Check:**

- `http://localhost:5173/` shows the booking page. The service list is empty: the desktop has not sent any service yet.
- `http://localhost:5173/staff` shows the login. Log in as `admin`. The Services page says "Services come from the Soteria desktop app. Turn a service off to hide it from booking." and has no services yet.

## 8. Start the desktop app with a fresh database

The demo uses the test data of a fresh desktop database. Move your real database aside first, so the demo does not change it. The database is in the app data folder of `com.pki.soteria`:

| System | File |
| --- | --- |
| Linux | `~/.local/share/com.pki.soteria/soteria-db` |
| macOS | `~/Library/Application Support/com.pki.soteria/soteria-db` |
| Windows | `%APPDATA%\com.pki.soteria\soteria-db` |

On Linux, for example:

```bash
mv ~/.local/share/com.pki.soteria/soteria-db ~/.local/share/com.pki.soteria/soteria-db.real
```

Then start the app, in a new terminal:

```bash
cd apps/desktop
deno install
deno task tauri dev
```

The first start makes a new database with test data. Register an account and log in.

**Check:** open **Appointments**. The page shows the info Banner "The web portal is not set up." with "Set up…", the status "Not synced yet", and Refresh is off.

## 9. Connect the desktop to the web portal

On the Appointments page, click **Web connection…**:

1. Web address: `http://localhost:3000`
2. Key: the `DESKTOP_API_KEY` of `.env`
3. Click **Test connection**.
4. Click **Save**.

**Check:**

- After Test connection, the dialog shows "Connected". With a wrong key it shows an error.
- After Save, the page shows "Syncing…", then "Last sync HH:MM", and no Banner.
- Reload `http://localhost:5173/`: the published test services show, each with its duration and price (for example "1 h · $165.00"). Archived and draft services do not show.
- On the staff Services page, each row shows name, category, duration, price, version and an "Available" switch.

The setup is ready. Do a full run of section 10 before the audience comes.

## 10. Demo flow

Do each part and check its result.

### 10.1 A new price goes to the web

1. On the desktop, open a published service, change its price, and click **Publish**.
2. Reload the booking page.

**Check:** the service shows the new price. A change that is not published does not go to the web: the web shows only published versions.

### 10.2 A customer books, staff approve

1. On `http://localhost:5173/`, book a service: a date in the future, a name and an email. Write down the appointment number (for example `RDV-000001`) and the email.
2. On `http://localhost:5173/staff`, approve the booking.
3. On the desktop Appointments page, click **Refresh**.

**Check:** the appointment shows as `RDV-000001` at the booked time in your local time zone, with the customer. Service orders has a new order in En attente with one service line at the price of the service.

### 10.3 The customer cancels

1. On `http://localhost:5173/track`, enter the appointment number and the email of 10.2, and cancel.
2. On the desktop, click **Refresh**.

**Check:** the appointment leaves the calendar. Its service order is Archivé (Service orders, with the show archived switch on). A rejection by staff gives the same result.

### 10.4 Staff hide a service

1. On the staff Services page, turn off **Available** for one service.
2. Reload the booking page.

**Check:** the service is not on the booking page. Turn the switch on again, reload, and it is back.

A service that the desktop archives is also hidden. After a Restore on the desktop, staff turn it on again with the switch.

### 10.5 The web is down

1. Stop the web database: `docker compose stop db`.
2. On the desktop, click **Refresh** on Appointments.
3. Start the database again: `docker compose start db`. Wait about 5 seconds.
4. Click **Try again**.

**Check:** step 2 shows the error Banner "Could not reach the web portal: …" with "Try again". Publish and the rest of the desktop still work. After step 4 the Banner goes away. A service published while the web was down is sent at this sync.

## 11. After the demo

1. Stop the desktop app, the web frontend and the web backend (Ctrl+C in each terminal).
2. Stop the database: `docker compose stop db`. To also delete the demo web data: `docker compose down -v`.
3. Put your real desktop database back. On Linux:

```bash
rm ~/.local/share/com.pki.soteria/soteria-db
mv ~/.local/share/com.pki.soteria/soteria-db.real ~/.local/share/com.pki.soteria/soteria-db
```

**Check:** the desktop app opens with your own data.

## Troubleshooting

| Symptom | Cause and fix |
| --- | --- |
| A new price or service does not show on the booking page | The page reads services only when it loads: reload it. Make sure the service is published (not only saved). |
| "The web portal refused the key." | The key in Web connection is not the `DESKTOP_API_KEY` of `.env`. Restart the web backend after a change of `.env`. |
| "The web portal can't be reached." | The web backend or the database does not run (steps 4 and 5), or the address is not `http://localhost:3000`. |
| A booking does not show on the desktop | The booking is still pending: approve it on `/staff`, then click Refresh. Only approved, cancelled and rejected bookings come to the desktop. |
| The lookup on `/track` says "This appointment doesn't exist." | The email is not the one of the booking. |
| A service is hidden on the web after a Restore on the desktop | Staff turn it on with the Available switch (this is the rule). |
| `docker` asks for root | Your user is not in the `docker` group, or you did not log in again after you added it. |
| Port 3000, 5173 or 5432 is in use | Stop the other program, or a previous run that is still open. |
| You changed the web address or the key in Web connection | The desktop clears its sync state and sends all services again at the next sync. Start with a clean web database (step 4) for a clean demo. |
