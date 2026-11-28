# Build and run rodeo without mise.
#   make build   compile a release build into ./bin/rodeo
#   make run     start ./bin/rodeo against hc (ARGS="--session work" for another session)
#   make clean   remove ./bin and cargo's target/
#
# rodeo needs zig 0.15.x to build libghostty-vt. If zig 0.15 is not on PATH,
# the build runs inside `nix shell nixpkgs#zig_0_15`.

BIN_DIR := bin

ZIG_OK := $(shell zig version 2>/dev/null | grep -q '^0\.15\.' && echo yes)
ifeq ($(ZIG_OK),yes)
CARGO := cargo
else
CARGO := nix shell nixpkgs\#zig_0_15 -c cargo
endif

# hc must be on PATH when rodeo runs. Use the one on PATH, else the newest herdr-core in the nix store.
HC_BIN_DIR ?= $(or $(patsubst %/,%,$(dir $(shell command -v hc 2>/dev/null))),$(patsubst %/,%,$(dir $(lastword $(sort $(wildcard /nix/store/*-herdr-core-*/bin/hc))))))

.PHONY: build run clean

build:
	$(CARGO) build --release --locked -p rodeo
	mkdir -p $(BIN_DIR)
	cp target/release/rodeo $(BIN_DIR)/rodeo

run: build
	@test -n "$(HC_BIN_DIR)" || { echo "hc not found: put herdr-core's hc on PATH or set HC_BIN_DIR"; exit 1; }
	PATH="$(HC_BIN_DIR):$$PATH" ./$(BIN_DIR)/rodeo $(ARGS)

clean:
	rm -rf $(BIN_DIR)
	$(CARGO) clean
