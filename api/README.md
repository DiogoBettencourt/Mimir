# api

Mimir's server: a Cloudflare Worker written in Rust with [workers-rs](https://github.com/cloudflare/workers-rs). It handles sign-in, access checks and campaign data, and serves the built [`web`](../web/README.md) files.

> **Status: not built yet.** Only the first [migration](migrations/0001_first_tables.sql) exists. The commands work once the crate and its `wrangler.toml` do too.

## Rules for this crate

- **Check access on every request.** The user must be signed in and belong to the campaign. All members can edit everything they can see; there are no roles.
- **Filter hidden content here.** Secret lore, unscouted planets, unrevealed orders and pool entries must never be sent to a player who can't see them.
- **Log every campaign change**, with who made it, so any player can undo it and the map can be replayed.
- **Draw from the secret pool here**, never in the browser. Keep the draw out of the change log that players see until the entry is revealed. If a player chooses a mission instead, return an unrevealed drawn one to the pool without showing it.
- **Apply battle results only when confirmed** by a player other than the one who reported them.
- **Batch database queries**, and stay within 10 ms of CPU and 50 D1 queries per request.
- **Keep game rules in [`shared`](../shared/README.md).** This crate loads data, calls the rules and saves the result.

## Sign-in

1. The browser goes to Discord with the `identify` scope, which gives the user's ID and name but no email address.
2. Discord returns the user to `/api/auth/callback`. The Worker checks that `state` matches the value it issued, then exchanges the code.
3. A new account also needs a valid invite code, which any player can create. While there are no accounts, `SETUP_CODE` is accepted instead.

## Configuration

`api/wrangler.toml` should contain:

```toml
name = "mimir"
main = "build/index.js"
compatibility_date = "2026-12-24"

[build]
command = "cargo install -q \"worker-build@^0.9\" && worker-build --release"

[assets]
directory = "../web/dist"
not_found_handling = "single-page-application"
run_worker_first = ["/api/*"]

[[d1_databases]]
binding = "DB"
database_name = "mimir"
database_id = "<printed by wrangler d1 create>"
migrations_dir = "migrations"

[[r2_buckets]]
binding = "IMAGES"
bucket_name = "mimir-images"
```

The `worker` crate needs its `d1` feature enabled.

| Secret | Purpose |
| --- | --- |
| `DISCORD_CLIENT_ID` | Identifies the Discord application |
| `DISCORD_CLIENT_SECRET` | Exchanges the sign-in code with Discord |
| `SETUP_CODE` | Admits the first account, and stops working once one exists |

Locally these go in `api/.dev.vars`, which must stay out of git. For the deployed Worker, use `npx wrangler secret put <name>`.

## Run

`web/dist/` must exist before the Worker starts, so [build `web`](../web/README.md#build) once first. Then, from `api/`:

```sh
npx wrangler d1 migrations apply mimir --local
npx wrangler dev
```

The API listens on <http://localhost:8787/api/>.

## Database changes

Create a migration from `api/`, then write its SQL in the new file under `api/migrations/`:

```sh
npx wrangler d1 migrations create mimir <description>
```

Apply it with `--local` first and `--remote` at release. Never edit a migration that has already been applied to the live database; add another one.

Each table has a record with the same fields in [`shared`](../shared/README.md). Change both together. `cargo test -p shared` applies the migrations to an empty SQLite database and compares them.

Deployment, backup and restore steps are in the [main README](../README.md#deployment).
