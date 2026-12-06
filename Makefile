.DEFAULT_GOAL := help
.PHONY: help build start stop logs init-env check format unit-tests coverage rust-tests node-tests python-tests integration-tests meetup-tests e2e-tests browser-tests compose-e2e-tests auth-e2e-tests frontend-e2e-tests frontend-regression-tests test release

BACKEND := src/backend/Cargo.toml
CARGO_WORKSPACE := --locked --manifest-path $(BACKEND) --workspace
FRONTEND := npm --prefix StadtConnect
COVERAGE_DIR := $(CURDIR)/coverage/backend-unit
COVERAGE_PACKAGE := --manifest-path $(BACKEND) --locked -p stadtconnect-core
COVERAGE_REPORT := cargo llvm-cov report $(COVERAGE_PACKAGE)
COVERAGE_TARGET_DIR := $(if $(CARGO_TARGET_DIR),$(abspath $(CARGO_TARGET_DIR)),$(CURDIR)/src/backend/target)/llvm-cov-core-unit
BACKEND_MIN_COVERAGE := 80

help:                ## Verfügbare Ziele anzeigen
	@awk 'BEGIN {FS = ":.*## "} /^[a-z0-9-]+:.*## / {printf "  make %-18s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build:               ## Laufzeit-Images mit Compose bauen
	docker compose build

init-env:            ## Lokale Zugangsdaten erzeugen und bestehende Konfiguration erhalten
	@sh scripts/init-env.sh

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

unit-tests: coverage rust-tests node-tests python-tests ## Backend-Coverage und lokale Rust-, Node.js- und Python-Tests ausführen

rust-tests:
	cargo test $(CARGO_WORKSPACE)

node-tests:
	$(FRONTEND) run test:node

python-tests:
	$(FRONTEND) run test:python

coverage: export CARGO_LLVM_COV_TARGET_DIR := $(COVERAGE_TARGET_DIR)
coverage: ## Core-Unit-Tests messen, HTML und JSON exportieren und Mindestabdeckung prüfen
	cargo llvm-cov $(COVERAGE_PACKAGE) --lib --no-cfg-coverage --html --output-dir "$(COVERAGE_DIR)"
	$(COVERAGE_REPORT) --json --output-path "$(COVERAGE_DIR)/llvm-cov.json"
	$(COVERAGE_REPORT) --fail-under-lines $(BACKEND_MIN_COVERAGE) --show-missing-lines

integration-tests:   ## PostgreSQL-Integration in einem temporären Compose-Projekt prüfen
	sh scripts/test-compose.sh integration

meetup-tests:        ## S1-Treffensvertrag mit isoliertem PostgreSQL und HTTP über Compose prüfen
	sh scripts/test-compose.sh meetups

e2e-tests: browser-tests compose-e2e-tests auth-e2e-tests frontend-e2e-tests ## Lokale Browser-Tests und Compose-Smoke-Test ausführen

browser-tests:
	$(FRONTEND) run test:browser

compose-e2e-tests:
	sh scripts/test-compose.sh e2e

auth-e2e-tests:       ## Authentifizierung über Nginx, zwei Replikate, PostgreSQL und Chromium prüfen
	sh scripts/test-compose.sh auth

frontend-e2e-tests:   ## S1-Oberfläche über Nginx, Rust und PostgreSQL prüfen
	sh scripts/test-compose.sh frontend

frontend-regression-tests: ## Chromium- und Firefox-Regression im isolierten Stack prüfen
	sh scripts/test-compose.sh frontend-regression

test:                ## Alle lokalen Pflichtprüfungen einschließlich make check und Compose ausführen
	$(MAKE) --keep-going check unit-tests integration-tests meetup-tests e2e-tests

release:             ## Geschlossene Laufzeit-Images bauen, vollständig testen und lokal archivieren
	+python3 scripts/release.py
