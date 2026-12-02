.PHONY: build test install clean

ROOT := $(abspath $(dir $(lastword $(MAKEFILE_LIST))))

ifeq ($(wildcard $(HOME)/.cargo/bin),)
CARGO_ROOT := $(HOME)/.local
else
CARGO_ROOT := $(HOME)/.cargo
endif

build:
	cargo build --release --manifest-path "$(ROOT)/Cargo.toml"

test:
	cargo test --manifest-path "$(ROOT)/Cargo.toml"

install: build
	@if [ "$(CARGO_ROOT)" = "$(HOME)/.local" ]; then mkdir -p "$(HOME)/.local/bin"; fi
	cargo install --path "$(ROOT)" --root "$(CARGO_ROOT)" --force --locked

clean:
	cargo clean --manifest-path "$(ROOT)/Cargo.toml"
