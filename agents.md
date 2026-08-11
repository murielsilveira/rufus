# Agent Notes

## New endpoints / modules

- `src/modules/<name>/{handler,db,model}.rs` + empty `mod.rs`. Wire in `src/modules/mod.rs`.
- No code on `mod.rs` files, only modules and exports.
- Routes in `src/routes.rs` only — full `/api/v1/...` paths, one route per line, `#[rustfmt::skip]`.
- **handler** — validation, status codes. Use `AppJson`, `Id`, `AppError`. No SQL.
- **db** — SQL only. `get`/`update` return `Option`; `delete` returns `bool`. PATCH merges with existing row.
- Nested create/list: verify parent exists → `404` if missing.
- Creates → `201`. Missing resource → `404`.

## IDs

- Reuse `Id` from `src/id.rs` for all PKs/FKs (paths, JSON, models, `.bind()`).
- Schema: `SERIAL` / `INTEGER` for id columns.

## Database

- No `ON DELETE CASCADE`. Delete descendants in app code (transaction) — see `boards/db.rs`, `columns/db.rs`.
- New schema: paired migration `YYYYMMDDHHMMSS_*.up.sql` + `.down.sql` (UTC timestamp prefix). Never run from `main.rs` — user runs `make migrate`.

## Tests

- `TEST_DATABASE_URL` only — never `DATABASE_URL`.
- Integration tests in `tests/api.rs` (`create_app` + `axum-test`).
- New tables: add to `reset_db` `TRUNCATE ... RESTART IDENTITY`.

## API

- Errors: `{ "error": "..." }`. Deletes: `204`.
- Update `api.http` when adding routes (match existing format).

## Logging

- Custom formatter in `logging.rs`. If changing logs: keep defaults (no required env vars), aligned INFO/SQL/HTTP labels, and colors.
