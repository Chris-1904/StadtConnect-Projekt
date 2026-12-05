.DEFAULT_GOAL := help
.PHONY: help build start stop logs check format unit-tests integration-tests e2e-tests test

BACKEND := src/backend/Cargo.toml
CARGO_WORKSPACE := --locked --manifest-path $(BACKEND) --workspace
FRONTEND := npm --prefix StadtConnect

help:                ## Verfügbare Ziele anzeigen
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  make %-18s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build:               ## Frontend- und Backend-Images mit Compose bauen
	docker compose build

start:               ## Entwicklungsstack starten und auf Healthchecks warten
	docker compose up -d --wait

stop:                ## Entwicklungsstack anhalten und Daten erhalten
	docker compose stop

logs:                ## Logs von Frontend, Backend und PostgreSQL verfolgen
	docker compose logs -f frontend backend postgres

check:               ## Rust-Formatierung, Cargo-Check und Clippy prüfen
	cargo fmt --manifest-path $(BACKEND) --all --check
	cargo check $(CARGO_WORKSPACE) --all-targets
	cargo clippy $(CARGO_WORKSPACE) --all-targets -- -D warnings

format:              ## Rust-Workspace mit rustfmt formatieren
	cargo fmt --manifest-path $(BACKEND) --all

unit-tests:          ## Lokale Rust-, Node.js- und Python-Tests ausführen
	cargo test $(CARGO_WORKSPACE)
	$(FRONTEND) run test:node
	$(FRONTEND) run test:python

integration-tests:   ## PostgreSQL-Integration in einem temporären Compose-Projekt prüfen
	sh scripts/test-compose.sh integration

e2e-tests:           ## Lokale Browser-Tests und Compose-Smoke-Test ausführen
	$(FRONTEND) run test:browser
	sh scripts/test-compose.sh e2e

test: unit-tests integration-tests e2e-tests ## Alle lokalen Tests einschließlich Compose ausführen
