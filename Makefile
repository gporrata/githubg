# Release install for the macOS app.
#
#   make build     release binary
#   make test      run the test suite
#   make install   install the binary and copy githubg.app into /Applications
#   make clean     remove build output

.PHONY: build test install clean

ROOT := $(abspath $(dir $(lastword $(MAKEFILE_LIST))))
APP := /Applications/githubg.app
STAGE := $(ROOT)/target/githubg.app
ICONSET := $(ROOT)/target/githubg.iconset
RELEASE := $(ROOT)/target/release/githubg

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
	rm -rf "$(STAGE)" "$(ICONSET)"
	mkdir -p "$(STAGE)/Contents/MacOS" "$(STAGE)/Contents/Resources" "$(ICONSET)"
	cp "$(ROOT)/packaging/Info.plist" "$(STAGE)/Contents/Info.plist"
	sips -z 16 16 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_16x16.png"
	sips -z 32 32 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_16x16@2x.png"
	sips -z 32 32 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_32x32.png"
	sips -z 64 64 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_32x32@2x.png"
	sips -z 128 128 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_128x128.png"
	sips -z 256 256 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_128x128@2x.png"
	sips -z 256 256 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_256x256.png"
	sips -z 512 512 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_256x256@2x.png"
	sips -z 512 512 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_512x512.png"
	sips -z 1024 1024 "$(ROOT)/assets/icon-white.png" --out "$(ICONSET)/icon_512x512@2x.png"
	iconutil -c icns "$(ICONSET)" -o "$(STAGE)/Contents/Resources/icon.icns"
	cp "$(RELEASE)" "$(STAGE)/Contents/MacOS/githubg"
	chmod +x "$(STAGE)/Contents/MacOS/githubg"
	-killall githubg
	@i=0; \
	while pgrep -x githubg >/dev/null; do \
		i=$$((i+1)); \
		if [ $$i -gt 40 ]; then echo "githubg is still running" >&2; exit 1; fi; \
		sleep 0.25; \
	done
	rm -rf "$(APP)"
	cp -R "$(STAGE)" "$(APP)"
	xattr -dr com.apple.quarantine "$(APP)" || true
	open "$(APP)"

clean:
	cargo clean --manifest-path "$(ROOT)/Cargo.toml"
