# load .env into Makefile, "-" ignores error if missing
# export passes vars to shell commands below
-include .env
export

.PHONY: db-setup db-reset migrate migrate-down

db-setup:
	createdb rufus_dev 2>/dev/null || true
	createdb rufus_test 2>/dev/null || true

db-reset:
	dropdb rufus_dev 2>/dev/null || true
	dropdb rufus_test 2>/dev/null || true
	$(MAKE) db-setup

migrate:
	cargo run --bin migrate

migrate-down:
	cargo run --bin migrate -- down
