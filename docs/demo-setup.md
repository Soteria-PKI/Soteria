# Demo setup: desktop app and web portal

This guide prepares a live demo of Soteria. In the demo, the desktop app publishes services to the web portal. A customer books a service, and staff approve it. The booking comes back to the desktop as an appointment with a service order.

Do the steps in order. Each step has a **Check**. Do not go to the next step until its check passes.

Time: about 45 minutes the first time (the app build is long), 10 minutes after that.

The presenter flow is in [demo-script.md](demo-script.md).

> **Test status.** The Linux steps were tested on NixOS on 2026-12-14, on a clean clone of `dev`. **Not tested on Windows/macOS on 2026-12-14.** The Windows and macOS commands come from the tool documentation. If a step fails on your system, write down the error and tell the team.
>
> **Why no moon commands.** This guide starts each part with its own command (`cargo run`, `deno task dev`, `deno task tauri build`). The `moon run` tasks do the same, but at their first run moon downloads Rust 1.100.1 and more tools. This takes time, needs the network, and fails on NixOS.

## How to read this guide

Most commands are the same on all systems. When a command is different, the step has a part for each system:

- **Linux**: bash or zsh.
- **Windows (PowerShell)**: Windows 10 or 11, PowerShell 5 or 7.
- **macOS**: zsh (the default terminal).

Run all commands at the root of the repository, unless the step gives a different folder.

## 1. Prerequisites

Install:

| Tool | Use | Check |
| --- | --- | --- |
| [Git](https://git-scm.com) | Get the code | `git --version` |
| [moon](https://moonrepo.dev/docs/install) (optional) | Project tasks; this guide does not need it | `moon --version` |
| [Deno](https://deno.com) | Desktop and web frontends | `deno --version` |
| [Rust](https://rustup.rs) (rustup) | Desktop and web backends | `cargo --version` |
| [Docker](https://docs.docker.com/get-docker/) with Compose | Web database (Postgres) | `docker compose version` |
| [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) | Desktop window and app build | see below |

### Linux

- Tauri: install `webkit2gtk` 4.1 and the other libraries of the Tauri page for your distribution.
- Docker: your user must be in the `docker` group. Log out and in again after you add it.
- NixOS: set `virtualisation.docker.enable = true;` and add `"docker"` to the `extraGroups` of your user, then rebuild.

### Windows (PowerShell)

- Tauri: install the Microsoft C++ Build Tools (workload "Desktop development with C++"). WebView2 is already on Windows 10 and 11.
- Rust: use the default `x86_64-pc-windows-msvc` toolchain of rustup.
- Docker: install Docker Desktop with the WSL 2 backend. Start Docker Desktop before step 4.

### macOS

- Tauri: install the Xcode Command Line Tools:

  ```bash
  xcode-select --install
  ```

- Docker: install Docker Desktop for your Mac (Apple silicon or Intel build). Start Docker Desktop before step 4.

**Check:** each command in the table prints a version.

## 2. Get the code

```bash
git clone git@github.com:Soteria-PKI/Soteria.git
cd Soteria
git checkout dev
git pull
```

You do not need to commit for the demo. The committed Git hooks in `.moon/hooks` call PowerShell. On Linux and macOS, run `moon sync hooks` one time before you commit.

**Check:** `git log --oneline -1` shows the newest commit of `dev`.

## 3. Make the `.env` file

The web backend, its database and its tools read `.env` at the root of the repository. Git ignores this file. Never commit it.

Copy the example file:

| System | Command |
| --- | --- |
| Linux, macOS | `cp .env.example .env` |
| Windows (PowerShell) | `Copy-Item .env.example .env` |

Make a random key for `DESKTOP_API_KEY`:

### Linux and macOS

```bash
od -An -N24 -tx1 /dev/urandom | tr -d ' \n'
```

### Windows (PowerShell)

```powershell
-join ((1..48) | % { '{0:x}' -f (Get-Random -Max 16) })
```

### All systems

Open `.env` in a text editor and set:

- `POSTGRES_DB`, `POSTGRES_USER`, `POSTGRES_PASSWORD`: for example `soteria`, `soteria` and a password of your choice.
- `POSTGRES_URL` and `DATABASE_URL`: `postgres://<user>:<password>@localhost:5432/<database>` with the same 3 values.
- `DESKTOP_API_KEY`: the random key. The desktop app sends this key to the web portal. You type it in step 11.
- `SESSION_COOKIE_SECURE=false` (the demo uses `http://localhost`).

**Check:** the file has no example values. This command prints `0`.

Linux and macOS:

```bash
grep -c 'change_me\|database_user' .env
```

Windows (PowerShell):

```powershell
(Select-String -Path .env -Pattern 'change_me','database_user').Count
```

## 4. Start the web database

For a clean demo, start with a clean web database. To delete the data of an old demo, run `docker compose down -v` first. This deletes all web data, also the staff account.

```bash
docker compose up -d db
```

**Check:** `docker compose ps` shows the `db` service as `running`, and this command prints `accepting connections`:

```bash
docker compose exec db pg_isready
```

## 5. Start the web backend

Open a new terminal at the root of the repository:

```bash
cd apps/web/backend
cargo run
```

On NixOS, use `nix-shell -p pkg-config openssl --run "cargo run"` in place of `cargo run` (tested on 2026-12-14). Steps 6 and 8 use the same kind of shell.

It applies the database migrations when it starts, then prints `listening on port 3000`. Keep this terminal open.

**Check:** run these 3 commands in another terminal. Replace `<key>` with the `DESKTOP_API_KEY` of `.env`. The 3 lines print `200`, `204` and `401`.

### Linux and macOS

```bash
curl -s -o /dev/null -w '%{http_code}\n' http://localhost:3000/api/public/services
curl -s -o /dev/null -w '%{http_code}\n' -H 'X-Api-Key: <key>' http://localhost:3000/api/desktop/ping
curl -s -o /dev/null -w '%{http_code}\n' -H 'X-Api-Key: wrong' http://localhost:3000/api/desktop/ping
```

### Windows (PowerShell)

Type `curl.exe`, not `curl`. In Windows PowerShell 5, `curl` is a different command.

```powershell
curl.exe -s -o NUL -w '%{http_code}\n' http://localhost:3000/api/public/services
curl.exe -s -o NUL -w '%{http_code}\n' -H 'X-Api-Key: <key>' http://localhost:3000/api/desktop/ping
curl.exe -s -o NUL -w '%{http_code}\n' -H 'X-Api-Key: wrong' http://localhost:3000/api/desktop/ping
```

## 6. Make the web staff account

At the root of the repository (the tool asks for the password 2 times):

```bash
cd apps/web/backend
cargo run --bin create_admin -- admin
```

**Check:** the tool ends without an error. You log in with this account in step 7.

## 7. Start the web frontend

Open a new terminal at the root of the repository:

```bash
cd apps/web/frontend
deno install
deno task dev
```

It prints the local address, normally `http://localhost:5173/`. Keep this terminal open.

**Check:**

- `http://localhost:5173/` shows the booking page. The service list is empty: the desktop did not send a service yet.
- `http://localhost:5173/staff` shows the login. Log in as `admin`. The Services page says "Services come from the Soteria desktop app. Turn a service off to hide it from booking." and has no services yet.

## 8. Build the desktop app

The demo uses the built desktop app, not the development mode. A built app starts faster and has no developer tools.

Tauri builds an app only for the system that runs the build. Build the Windows app on Windows and the macOS app on a Mac.

At the root of the repository:

```bash
cd apps/desktop
deno install
deno task tauri build
```

The first build can take 10 minutes or more.

The build writes the program to `target/release/` and the installers to `target/release/bundle/`, at the root of the repository. Check the exact file names in the folder. The names contain the version, for example `0.1.0`.

| System | Program | Installers in `target/release/bundle/` |
| --- | --- | --- |
| Linux | `target/release/soteria` | `deb/` and `rpm/` |
| Windows | `target\release\soteria.exe` | `msi/` (`.msi`) and `nsis/` (`-setup.exe`) |
| macOS | `target/release/soteria` | `macos/Soteria.app` and `dmg/` (`.dmg`) |

**Check:** the program file of the table is there, and `target/release/bundle/` has at least one installer folder.

If the build makes the program but one installer fails, you can use the program file in step 9.

On NixOS, run the build in a shell with the Tauri libraries (tested on 2026-12-14):

```bash
nix-shell -p pkg-config gtk3 webkitgtk_4_1 libsoup_3 openssl glib cairo pango gdk-pixbuf atk --run "cd apps/desktop && deno task tauri build"
```

## 9. Start the built app with a fresh database

The demo uses the test data of a fresh desktop database. First, move your real database aside, so the demo does not change it.

The database file is `soteria-db` in the app data folder of `com.pki.soteria`. The built app and the development mode use the same folder.

| System | App data folder |
| --- | --- |
| Linux | `~/.local/share/com.pki.soteria/` |
| Windows | `%APPDATA%\com.pki.soteria\` |
| macOS | `~/Library/Application Support/com.pki.soteria/` |

### Linux

Move the database aside:

```bash
mv ~/.local/share/com.pki.soteria/soteria-db ~/.local/share/com.pki.soteria/soteria-db.real
```

Start the app:

```bash
./target/release/soteria
```

On NixOS, start it in a shell with the libraries (tested on 2026-12-14):

```bash
nix-shell -p gtk3 webkitgtk_4_1 libsoup_3 openssl glib --run ./target/release/soteria
```

On Debian or Ubuntu you can also install the `.deb` file, and on Fedora the `.rpm` file.

### Windows (PowerShell)

Move the database aside:

```powershell
Move-Item "$env:APPDATA\com.pki.soteria\soteria-db" "$env:APPDATA\com.pki.soteria\soteria-db.real"
```

Start the app:

```powershell
.\target\release\soteria.exe
```

You can also install the app with the `.msi` file or the `-setup.exe` file. Then start "Soteria" from the Start menu.

### macOS

Move the database aside:

```bash
mv ~/Library/Application\ Support/com.pki.soteria/soteria-db ~/Library/Application\ Support/com.pki.soteria/soteria-db.real
```

Start the app:

```bash
open target/release/bundle/macos/Soteria.app
```

You can also open the `.dmg` file and drag Soteria to Applications. The app is not signed. If macOS blocks it, right-click the app and click **Open**.

### All systems

If `mv` or `Move-Item` says that the file does not exist, you have no real database. Continue.

At the first start, the app makes a new database with the test data.

**Check:** the app shows the login.

## 10. Log in with the demo account

The test data has a demo account. Do not register a new account.

- Username: `demo`
- Password: `Demo2026!`

This password is for the test data only. Never use it on real data.

**Check:**

- After **Login**, the app shows the sidebar: Inventory, Incoming Items, Purchase Orders, Service Orders, Services and Appointments.
- Open **Appointments**. The page shows the info Banner "The web portal is not set up." with "Set up…", the status "Not synced yet", and Refresh is off.

## 11. Connect the desktop to the web portal

On the Appointments page, click **Web connection…**:

1. Web address: `http://localhost:3000`
2. Key: the `DESKTOP_API_KEY` of `.env`
3. Click **Test connection**.
4. Click **Save**.

**Check:**

- After Test connection, the dialog shows "Connected". With a wrong key, it shows an error.
- After Save, the page shows "Syncing…", then "Last sync HH:MM", and no Banner.
- Reload `http://localhost:5173/`: the published test services show, each with its duration and price (for example "1 h · $165.00"). Archived and draft services do not show.
- On the staff Services page, each row shows name, category, duration, price, version and an "Available" switch.

The setup is ready. Do a full run of section 12 before the audience comes.

## 12. Demo flow

Do each part and check its result. The presenter version of this flow is in [demo-script.md](demo-script.md).

### 12.1 A new price goes to the web

1. On the desktop, open a published service, change its price, and click **Publish**.
2. Reload the booking page in the browser.

The booking page reads the services only when it loads. Always reload it after a Publish.

**Check:** the service shows the new price. A change that is not published does not go to the web: the web shows only published versions.

### 12.2 A customer books, staff approve

1. On `http://localhost:5173/`, book a service: a date in the future, a name and an email. Write down the appointment number (for example `RDV-000001`) and the email.
2. On `http://localhost:5173/staff`, approve the booking.
3. On the desktop Appointments page, click **Refresh**.

**Check:** the appointment shows as `RDV-000001` at the booked time in your local time zone, with the customer. Service Orders has a new order in En attente with one service line at the price of the service.

### 12.3 The customer cancels

1. On `http://localhost:5173/track`, enter the appointment number and the email of 12.2, and cancel.
2. On the desktop, click **Refresh**.

**Check:** the appointment leaves the calendar. Its service order is Archivé (Service Orders, with **Show archived** on). A rejection by staff gives the same result.

### 12.4 Staff hide a service

1. On the staff Services page, turn off **Available** for one service.
2. Reload the booking page.

**Check:** the service is not on the booking page. Turn the switch on again, reload, and it is back.

When the desktop archives a service, the web also hides it. After a Restore on the desktop, staff turn it on again with the switch.

### 12.5 The web is down

1. Stop the web database: `docker compose stop db`.
2. On the desktop, click **Refresh** on Appointments.
3. Start the database again: `docker compose start db`. Wait about 5 seconds.
4. Click **Try again**.

**Check:** step 2 shows the error Banner "Could not reach the web portal: …" with "Try again". Publish and the rest of the desktop still work. After step 4, the Banner goes away. The next sync sends a service that you published while the web was down.

## 13. The evening before the demo

1. Do one full rehearsal: follow [demo-script.md](demo-script.md) from start to end on the built app.
2. Close the desktop app.
3. Delete the rehearsal data of the desktop: the file `soteria-db` in the app data folder (step 9). Keep `soteria-db.real`.

   | System | Command |
   | --- | --- |
   | Linux | `rm ~/.local/share/com.pki.soteria/soteria-db` |
   | Windows (PowerShell) | `Remove-Item "$env:APPDATA\com.pki.soteria\soteria-db"` |
   | macOS | `rm ~/Library/Application\ Support/com.pki.soteria/soteria-db` |

4. Stop the web backend and the web frontend (Ctrl+C in each terminal).
5. Delete the web data: `docker compose down -v`.
6. Do steps 4, 5, 6, 7, 9 (start only), 10 and 11 again. You must do step 6 again, because `down -v` deletes the staff account.
7. Do not change data after this. On demo day, start at the Check of step 11.

The test data has appointments on the demo day (2026-12-15). Three purchase orders arrive "today", "tomorrow" and "in 5 days", counted from the day of the first start. For these 3 rows to match the demo day, do items 3 to 6 of this list on the morning of the demo.

## 14. If something fails during the demo

- **A new price or service does not show on the web:** reload the booking page.
- **Error Banner on Appointments:** click **Try again**.
- **"Try again" does not help:** stop the web backend with Ctrl+C. Start it again with `cargo run` in `apps/web/backend`. Then click **Try again**.
- **The built app does not start or stops:** in `apps/desktop`, start the development mode with `deno task tauri dev`. It uses the same database.

## 15. After the demo

1. Close the desktop app. Stop the web frontend and the web backend (Ctrl+C in each terminal).
2. Stop the database: `docker compose stop db`. To also delete the demo web data, run `docker compose down -v`.
3. Put your real desktop database back.

### Linux

```bash
rm ~/.local/share/com.pki.soteria/soteria-db
mv ~/.local/share/com.pki.soteria/soteria-db.real ~/.local/share/com.pki.soteria/soteria-db
```

### Windows (PowerShell)

```powershell
Remove-Item "$env:APPDATA\com.pki.soteria\soteria-db"
Move-Item "$env:APPDATA\com.pki.soteria\soteria-db.real" "$env:APPDATA\com.pki.soteria\soteria-db"
```

### macOS

```bash
rm ~/Library/Application\ Support/com.pki.soteria/soteria-db
mv ~/Library/Application\ Support/com.pki.soteria/soteria-db.real ~/Library/Application\ Support/com.pki.soteria/soteria-db
```

**Check:** the desktop app opens with your own data.

## Troubleshooting

| Symptom | Cause and fix |
| --- | --- |
| A new price or service does not show on the booking page | The page reads services only when it loads: reload it. Make sure that you published the service (Save alone does not send it). |
| "The web portal refused the key." | The key in Web connection is not the `DESKTOP_API_KEY` of `.env`. Restart the web backend after a change of `.env`. |
| "The web portal can't be reached." | The web backend or the database does not run (steps 4 and 5), or the address is not `http://localhost:3000`. |
| A booking does not show on the desktop | The booking is still pending: approve it on `/staff`, then click Refresh. Only approved, cancelled and rejected bookings come to the desktop. |
| The lookup on `/track` says "This appointment doesn't exist." | The email is not the one of the booking. |
| A service is hidden on the web after a Restore on the desktop | Staff turn it on with the Available switch (this is the rule). |
| The login refuses `demo` | The database is older than the demo account. Move it aside and start again (step 9). |
| The app shows your real data, not the test data | The app found the old `soteria-db`. Close the app and do step 9 again. |
| One installer fails at the end of the build | The program file is still in `target/release/`. Start it directly (step 9). |
| `docker` asks for root (Linux) | Your user is not in the `docker` group, or you did not log in again after you added it. |
| `docker compose` cannot connect (Windows, macOS) | Docker Desktop does not run. Start it and wait until it shows that it runs. |
| `curl` in PowerShell asks for parameters or prints an object | You used the `curl` alias of PowerShell. Type `curl.exe`. |
| Port 3000, 5173 or 5432 is in use | Stop the other program, or a previous run that is still open. |
| You changed the web address or the key in Web connection | The desktop clears its sync state and sends all services again at the next sync. Start with a clean web database (step 4) for a clean demo. |
