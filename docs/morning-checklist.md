# Demo day: morning checklist

Do these steps on the morning of the demo, on the demo laptop (Linux, NixOS), at the root of the repository (`/home/niko/bajoding/Soteria`, branch `dev`). Each step has a check. The full guide is [demo-setup.md](demo-setup.md), and the presenter flow is [demo-script.md](demo-script.md).

Before you start: the desktop app is already built (`target/release/soteria`), and `.env` is already in the repository root. If `git pull` brings new code, build the app again with step 8 of the guide.

## 1. Desktop database (already done on 2026-12-15)

The desktop database `soteria-db` already holds the full test data, made on 2026-12-15 by the built app. Your real data is in the backup `soteria-db.real-2026-12-15`. Do not move or delete any file in this step.

**Check:** `ls ~/.local/share/com.pki.soteria/` shows `soteria-db` and `soteria-db.real-2026-12-15`.

If you open the app before the demo and change data, or if the demo is on another day, make the test data again: stop the app, delete `soteria-db` (never the backup), and start the app one time.

## 2. Start a clean web database

```bash
docker compose up -d db
```

**Check:** `docker compose exec db pg_isready` prints `accepting connections`.

## 3. Start the web backend

In a new terminal:

```bash
cd apps/web/backend
nix-shell -p pkg-config openssl --run "cargo run"
```

**Check:** it prints `listening on port 3000`. Keep this terminal open.

## 4. Make the web staff account

The web database is new, so the old account is gone. In another terminal (the tool asks for the password 2 times):

```bash
cd apps/web/backend
nix-shell -p pkg-config openssl --run "cargo run --bin create_admin -- admin"
```

**Check:** the tool ends without an error.

## 5. Start the web frontend

In a new terminal:

```bash
cd apps/web/frontend
deno task dev
```

**Check:** `http://localhost:5173/` shows the booking page, and `http://localhost:5173/staff` lets you log in as `admin`. Keep this terminal open.

## 6. Start the desktop app and log in

In a new terminal, at the root of the repository:

```bash
nix-shell -p gtk3 webkitgtk_4_1 libsoup_3 openssl glib --run ./target/release/soteria
```

Log in with username `demo` and password `Demo2026!`.

**Check:** "Service orders" opens. Appointments shows the appointments of today.

## 7. Connect the desktop app to the web portal

On the Appointments page, click **Web connection…**:

- Web address: `http://localhost:3000`
- Key: the value of `DESKTOP_API_KEY` in `.env`

Click **Test connection**, then **Save**.

**Check:** the dialog shows "Connected". After Save, the page shows "Last sync HH:MM" and no Banner. Reload `http://localhost:5173/`: the published services show with their prices.

## 8. Rehearse once

Follow [demo-script.md](demo-script.md) one time from start to end. After each publish on the desktop, reload the booking page.

**Check:** each screen of the script shows what the script says.

## If something fails

- A new price does not show on the web: reload the booking page.
- Error Banner on Appointments: click **Try again**.
- "Try again" does not help: stop the web backend (Ctrl+C) and start it again with step 3. Then click **Try again**.
- The built app does not start: in `apps/desktop`, run `nix-shell -p pkg-config gtk3 webkitgtk_4_1 libsoup_3 openssl glib cairo pango gdk-pixbuf atk --run "deno task tauri dev"`. It uses the same database.

## After the demo

1. Stop the desktop app, the web frontend and the web backend (Ctrl+C in each terminal).
2. Stop the web database: `docker compose stop db`.
3. Put your real desktop database back:

```bash
rm ~/.local/share/com.pki.soteria/soteria-db
mv ~/.local/share/com.pki.soteria/soteria-db.real-2026-12-15 ~/.local/share/com.pki.soteria/soteria-db
```

**Check:** the desktop app opens with your own data.
