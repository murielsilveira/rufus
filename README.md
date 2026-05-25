# Rufus

Kanban REST API — `http://localhost:9001/api/v1`

Needs Rust + PostgreSQL.

| Command         | What it does                                   |
| --------------- | ---------------------------------------------- |
| `make db-setup` | Copy `.env.example` → `.env`, create databases |
| `make db-reset` | Drop databases and run `db-setup` again        |

First time:

```bash
make db-setup
cargo run
```

Tests:

```bash
cargo test
```

Edit `.env` if your Postgres credentials differ from `.env.example`.
