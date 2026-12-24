.PHONY: build run examples fmt lint test check go clean

build:
	cargo build --release

# make run EXAMPLE=60_rpg
EXAMPLE ?= 60_rpg

run: build
	./target/release/lumen examples/$(EXAMPLE)

# Runs every example for a few seconds without a window. One that is still running
# then has not failed, and is stopped, which `timeout` answers with 124.
examples: build
	@ls -d examples/*/ | xargs -P 4 -I {} sh -c '\
		output=$$(LUMEN_HEADLESS=1 timeout 3 ./target/release/lumen {} 2>&1); status=$$?; \
		if [ $$status = 124 ] || [ $$status = 0 ]; then echo "ok    {}"; \
		else echo "FAIL  {}"; echo "$$output"; exit 1; fi'

fmt:
	cargo fmt --check

lint:
	cargo clippy --all-targets -- -D warnings

test:
	cargo test --release

check: fmt lint test examples

# The Go version, which needs SDL2.
go:
	go build -o dist/lumen ./cmd

clean:
	rm -rf target dist
