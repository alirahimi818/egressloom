# GNU Make 3.81+, POSIX shell. Keep normal installations ahead of the optional lab.
.DEFAULT_GOAL := help
ifeq ($(shell command -v cargo 2>/dev/null),)
LAB := $(abspath ../.egressloom-local/.lab)
ifneq ($(wildcard $(LAB)/cargo/bin/cargo),)
export CARGO_HOME := $(LAB)/cargo
export RUSTUP_HOME := $(LAB)/rustup
CARGO := $(CARGO_HOME)/bin/cargo
export PATH := $(CARGO_HOME)/bin:$(PATH)
endif
endif

CARGO ?= cargo
CLI := egressloom-offline
OUT := $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
DEV := $(OUT)/dev/bin
INPUT ?= examples/offline/request.json
ROUNDS ?= 50
SCHEMA ?= examples/offline/record-schema.json
export SCHEMA INPUT CASE SEED ROUNDS POLICY

.PHONY: help setup build release install reload uninstall self-test inspect inspect-record packs
.PHONY: fmt lint test test-core test-release random replay extended bench report
.PHONY: check baseline panel package test-install clean

help: ## Show commands and common overrides
	@awk -F ':.*## ' '/^[a-z-]+:.*## / {printf "  %-17s %s\n", $$1, $$2}' Makefile
	@echo 'Overrides: INPUT=path POLICY=path ROUNDS=50 SEED=ab CASE=...'

setup: ## Fetch locked Rust dependencies
	$(CARGO) fetch --locked

build: ## Build debug binaries
	$(CARGO) build --locked --features routes --bins

release: ## Build the unified CLI locally (no tag or publication)
	$(CARGO) build --locked --release --features routes --bin egressloom

install: build ## Install the unified development CLI under target/dev/bin
	@set -eu; mkdir -p "$(DEV)"; stage=$$(mktemp "$(DEV)/.cli.XXXXXXXX"); \
	trap 'rm -f "$$stage"' EXIT; \
	install -m 755 "$(OUT)/debug/egressloom" "$$stage"; \
	"$$stage" self-test; mv -f "$$stage" "$(DEV)/egressloom"

reload: install ## Recompile and atomically refresh the local CLI

uninstall: ## Remove only the local development CLI
	rm -f "$(DEV)/egressloom"

self-test: export CLIENT := $(CLIENT)
ifneq ($(origin SETTINGS),undefined)
self-test: export EGRESSLOOM_SETTINGS := $(SETTINGS)
endif
self-test: ## Check offline protection or a synthetic CLIENT route with optional SETTINGS
ifeq ($(origin CLIENT),undefined)
ifneq ($(origin SETTINGS),undefined)
	@echo "Specify CLIENT with SETTINGS" >&2; exit 2
endif
	$(CARGO) run --quiet --locked --bin $(CLI) -- self-test
else
	$(CARGO) build --locked --features routes --bin egressloom
	python3 evaluation/client/native.py "$(OUT)/debug/egressloom" "$$CLIENT" --self-test
endif

inspect: ## Inspect synthetic INPUT with optional POLICY
	@set --; if test -n "$$POLICY"; then set -- --policy "$$POLICY"; fi; \
	$(CARGO) run --quiet --locked --bin $(CLI) -- inspect "$$@" < "$$INPUT"

inspect-record: INPUT = examples/offline/record.json
inspect-record: ## Inspect synthetic INPUT against a trusted SCHEMA
	@set --; if test -n "$$POLICY"; then set -- --policy "$$POLICY"; fi; \
	$(CARGO) run --quiet --locked --bin $(CLI) -- inspect-record --schema "$$SCHEMA" "$$@" < "$$INPUT"

packs: ## Print pack inventory as JSON
	@$(CARGO) run --quiet --locked --bin $(CLI) -- packs

fmt: ## Format Rust sources
	$(CARGO) fmt --all

lint: ## Check formatting and Clippy without editing
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --locked --all-targets --features routes -- -D warnings

test: ## Run the development test suite
	$(CARGO) test --locked

test-core: ## Run fast engine and policy tests
	$(CARGO) test --locked --lib --test policy --test offline --test catalog --test records

test-release: ## Run optimized tests
	$(CARGO) test --locked --release

random: ## Generate ROUNDS rounds, optionally with hexadecimal SEED
	@unset EL_CASE EL_SEED; if test -n "$$SEED"; then export EL_SEED="$$SEED"; fi; \
	EL_ROUNDS="$$ROUNDS" $(CARGO) test --locked --release --test generated generated_matrix -- --nocapture

replay: ## Replay a specific CASE ID
	@test -n "$$CASE" || { echo 'Set CASE to a generated ID' >&2; exit 2; }
	EL_CASE="$$CASE" $(CARGO) test --locked --release --test generated generated_matrix -- --nocapture

extended: test-release random ## Optimized suite and expanded random matrix

bench: ## Time synthetic workloads (not a production benchmark)
	$(CARGO) test --locked --release --test workload -- --nocapture --test-threads=1

report: ## Save inventory reports under target/reports
	@mkdir -p "$(OUT)/reports"
	@$(MAKE) --no-print-directory packs > "$(OUT)/reports/packs.json"

baseline: panel ## Verify deterministic local panel output
	$(CARGO) run --locked --bin egressloom -- --check

panel: ## Generate the local coverage panel report
	$(CARGO) run --locked --bin egressloom -- --panel

check: lint test baseline ## Run the same checks as branch CI
	$(CARGO) test --locked --features routes --lib --example client --test launch
	python3 evaluation/client/test_portable.py
	python3 evaluation/client/test_self_test.py

FORMAT ?= archive
export FORMAT
package: ## Build archive or set FORMAT=dmg, pkg, deb, rpm or msi
ifeq ($(FORMAT),archive)
	sh examples/offline/package.sh
else ifeq ($(FORMAT),msi)
	sh packaging/windows/package.sh
else
package: release
	sh packaging/native.sh "$$FORMAT"
endif

test-install: release ## Rehearse installation, upgrade, rollback and removal
	sh evaluation/deployment/offline.sh
	sh evaluation/deployment/upgrade.sh
	@set -eu; host=$$(rustc -vV | sed -n 's/^host: //p'); \
	work=$$(mktemp -d); trap 'rm -rf "$$work"' EXIT; \
	tar -xzf "$(OUT)/egressloom-offline-$$host.tar.gz" -C "$$work"; \
	sh evaluation/deployment/user-install.sh "$$work"; \
	cp "$(OUT)/release/egressloom" "$$work/egressloom"; \
	sh evaluation/deployment/user-install.sh "$$work" egressloom

clean: ## Remove Cargo outputs, reports and the development install
	$(CARGO) clean

.PHONY: test-clients-linux
test-clients-linux: ## Build fresh Linux fixtures and run without external networking
	sh evaluation/client/linux/test.sh

.PHONY: doctor
doctor: export CLIENT := $(CLIENT)
doctor: export SETTINGS := $(SETTINGS)
doctor: ## Validate SETTINGS or check one trusted CLIENT version on PATH
ifneq ($(origin SETTINGS),undefined)
	$(CARGO) run --locked --quiet --bin egressloom -- doctor --check-settings "$$SETTINGS"
else
	$(CARGO) run --locked --quiet --bin egressloom -- doctor "$${CLIENT:-codex}"
endif
