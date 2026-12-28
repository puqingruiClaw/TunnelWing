# TunnelWing — top-level developer entry points.
#
# Everything here is a thin wrapper over Cargo / Docker / scripts,
# so the underlying tools remain first-class citizens.

.PHONY: help build test lint format app app-open app-signed dmg dmg-open dmg-signed notarize sshd-up sshd-down sshd-logs sshd-smoke sshd-status clean

help:  ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?##' $(MAKEFILE_LIST) | awk 'BEGIN{FS=":.*?## "}{printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

build:  ## Build the Rust desktop app
	cargo build --locked

test:  ## Run Rust unit tests
	cargo test --locked

lint:  ## Check Rust formatting and Clippy
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings

format:  ## Format the Rust application
	cargo fmt

app:  ## Build dist/rust/TunnelWing.app (release + ad-hoc sign)
	./scripts/make-app.sh

app-open:  ## Build dist/rust/TunnelWing.app and launch it
	./scripts/make-app.sh --open

app-signed:  ## Build a timestamped Developer ID app in dist/signed/
	./scripts/make-app.sh --signed

dmg:  ## Build a local disk image in dist/rust/
	./scripts/make-dmg.sh

dmg-open:  ## Build DMG and open it in Finder
	./scripts/make-dmg.sh --open

dmg-signed:  ## Sign the app and disk image in dist/signed/
	./scripts/make-dmg.sh --signed

notarize:  ## Submit a freshly signed DMG to Apple and verify it in dist/notarized/
	./scripts/make-dmg.sh --notarize

sshd-up:  ## Start test sshd container stack
	./scripts/test-sshd.sh up

sshd-down:  ## Stop and remove test containers + volumes
	./scripts/test-sshd.sh down

sshd-logs:  ## Follow sshd logs
	./scripts/test-sshd.sh logs

sshd-status:  ## Show compose status
	./scripts/test-sshd.sh status

sshd-smoke:  ## Smoke: ssh into container and expect hello
	./scripts/test-sshd.sh smoke

clean:  ## Remove Rust build artifacts
	cargo clean
