CARGO ?= cargo

.PHONY: fmt-check fmt lint-pkg test-pkg test-run lint test build doc clean help

fmt-check:
	$(CARGO) fmt --all -- --check

fmt:
	$(CARGO) fmt --all

# Require PKG: clippy on one package
lint-pkg:
	@test -n "$(PKG)" || { echo "error: PKG is required (make lint-pkg PKG=<name>)" >&2; exit 2; }
	$(CARGO) clippy -p $(PKG) --all-targets -- -D warnings

# Require PKG and TEST: one lib test filter
test-pkg:
	@test -n "$(PKG)" || { echo "error: PKG is required (make test-pkg PKG=<name>)" >&2; exit 2; }
	@test -n "$(TEST)" || { echo "error: TEST is required (make test-pkg PKG=<name> TEST=<name>)" >&2; exit 2; }
	$(CARGO) test -p $(PKG) --lib $(TEST)

# Require PKG and TEST: single exact test
test-run:
	@test -n "$(PKG)" || { echo "error: PKG is required (make test-run PKG=<name>)" >&2; exit 2; }
	@test -n "$(TEST)" || { echo "error: TEST is required (make test-run PKG=<name> TEST=<name>)" >&2; exit 2; }
	$(CARGO) test -p $(PKG) --lib $(TEST) -- --exact

lint:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

test:
	$(CARGO) test --workspace --all-targets

build:
	$(CARGO) build --workspace

doc:
	$(CARGO) doc --workspace --no-deps

clean:
	$(CARGO) clean

help:
	@echo "fmt-check fmt lint-pkg test-pkg test-run lint test build doc clean"
