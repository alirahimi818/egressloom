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
.PHONY: check baseline panel package test-install test-upgrade test-container clean

help: ## Show commands and common overrides
	@awk -F ':.*## ' '/^[a-z-]+:.*## / {printf "  %-17s %s\n", $$1, $$2}' Makefile
	@echo 'Overrides: INPUT=path POLICY=path ROUNDS=50 SEED=ab CASE=...'

setup: ## Fetch locked Rust dependencies
	$(CARGO) fetch --locked

build: ## Build debug binaries
	$(CARGO) build --locked --bins

release: ## Build optimized host CLI locally (no tag or publication)
	$(CARGO) build --locked --release --bin $(CLI)

install: build ## Install a tested debug CLI under target/dev/bin
	@set -eu; mkdir -p "$(DEV)"; stage=$$(mktemp "$(DEV)/.cli.XXXXXXXX"); \
	trap 'rm -f "$$stage"' EXIT; \
	install -m 755 "$(OUT)/debug/$(CLI)" "$$stage"; \
	"$$stage" self-test; mv -f "$$stage" "$(DEV)/$(CLI)"

reload: install ## Recompile and atomically refresh the local CLI

uninstall: ## Remove only the local development CLI
	rm -f "$(DEV)/$(CLI)"

self-test: ## Check offline masking, restoration and denial
	$(CARGO) run --quiet --locked --bin $(CLI) -- self-test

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
	$(CARGO) clippy --locked --all-targets -- -D warnings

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
	$(CARGO) run --locked --bin egressloom

check: lint test baseline test-client-controls test-bridge ## Run the same checks as branch CI

package: ## Create the local unsigned native archive
	sh examples/offline/package.sh

test-install: ## Exercise installation and removal in a private prefix
	sh evaluation/deployment/offline.sh

test-upgrade: ## Build an archive and rehearse rollback
	sh evaluation/deployment/upgrade.sh

test-container: ## Probe the built Linux archive in isolated Docker
	sh evaluation/deployment/container.sh

clean: ## Remove Cargo outputs, reports and the development install
	$(CARGO) clean

.PHONY: test-upgrade-alpha
test-upgrade-alpha: ## Rehearse rollback from the current build to pinned alpha.1
	sh evaluation/deployment/upgrade-alpha.sh

.PHONY: test-clients
test-clients: ## Rehearse Codex and OpenCode HTTPS probes outside the checkout
	$(CARGO) build --locked --example client
	python3 evaluation/client/portable.py "$(OUT)/debug/examples/client"

.PHONY: test-clients-linux
test-clients-linux: ## Build fresh Linux fixtures and run without external networking
	sh evaluation/client/linux/test.sh

CLIENT ?= codex
doctor: export CLIENT := $(CLIENT)
.PHONY: doctor test-doctor
doctor: ## Check one trusted client on PATH (CLIENT=codex, opencode or claude)
	$(CARGO) run --locked --quiet --bin egressloom-doctor -- "$$CLIENT"

test-doctor: ## Exercise the isolated client compatibility command
	$(CARGO) test --locked --test doctor

.PHONY: test-user-install
test-user-install: package ## Test the POSIX user installer in disposable homes
	@set -eu; host=$$(rustc -vV | sed -n 's/^host: //p'); \
	work=$$(mktemp -d); trap 'rm -rf "$$work"' EXIT; \
	tar -xzf "$(OUT)/egressloom-offline-$$host.tar.gz" -C "$$work"; \
	sh evaluation/deployment/user-install.sh "$$work"

.PHONY: demo-client self-test-client
self-test-client: ## Check masked delivery, TLS rejection and recovery for CLIENT
demo-client self-test-client: export CLIENT := $(CLIENT)
ifneq ($(origin SETTINGS),undefined)
demo-client self-test-client: export EGRESSLOOM_SETTINGS := $(SETTINGS)
endif
demo-client: ## Run one local synthetic TLS demo (CLIENT=codex, opencode or claude)
demo-client self-test-client:
	$(CARGO) build --locked --example client
	python3 evaluation/client/native.py "$(OUT)/debug/examples/client" "$$CLIENT" $(if $(filter self-test-client,$@),--self-test)

.PHONY: test-client-controls
test-client-controls: ## Verify preflight refusal and cancellation without real clients
	python3 evaluation/client/test_portable.py
	python3 evaluation/client/test_self_test.py
	python3 -I -S evaluation/client/bundle/test_bundle.py

.PHONY: test-bridge
test-bridge: ## Check native per-launch credential isolation
	$(CARGO) test --locked --example client

.PHONY: check-settings
check-settings: export SETTINGS := $(SETTINGS)
check-settings: ## Validate SETTINGS=routes.json without starting clients
	$(CARGO) run --locked --quiet --bin egressloom-doctor -- --check-settings "$$SETTINGS"

.PHONY: package-client
package-client: ## Build the unsigned standalone synthetic route check (POSIX)
	$(CARGO) build --locked --release --example client
	python3 -I -S evaluation/client/bundle/build.py "$(OUT)" "$$(rustc -vV | sed -n 's/^host: //p')"

.PHONY: test-client-package test-client-package-linux
test-client-package: package-client ## Exercise the portable check with trusted clients on PATH
	sh evaluation/client/bundle/check.sh "$(OUT)/egressloom-check-$$(rustc -vV | sed -n 's/^host: //p').pyz"

test-client-package-linux: ## Exercise the bundle in an isolated Linux runtime
	sh evaluation/client/linux/test.sh standalone
