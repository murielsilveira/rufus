# Rufus

Kanban REST API — `http://localhost:9001/api/v1`

Needs Rust + PostgreSQL.

| Command             | What it does                |
| ------------------- | --------------------------- |
| `make db-setup`     | Create databases            |
| `make db-reset`     | Drop and recreate databases |
| `make migrate`      | Run migrations              |
| `make migrate-down` | Revert last migration       |

First time:

```bash
cp .env.example .env
make db-setup
make migrate
cargo run
```

Tests:

```bash
cargo test
```

Edit `.env` if your Postgres credentials differ from `.env.example`.
