.PHONY: build run editor examples fmt lint test check clean

# What runs games: target/release/lumen.
build:
	cargo build --release -p lumen-cli

# make run EXAMPLE=60_rpg
EXAMPLE ?= 60_rpg

run: build
	./target/release/lumen examples/$(EXAMPLE)

editor:
	cargo run --release -p studio -- examples/$(EXAMPLE)

# Runs every example for a few seconds without a window. One that is still running
# then has not failed, and is stopped, which `timeout` answers with 124.
examples: build
	@ls -d examples/*/ | xargs -P 4 -I {} sh -c '\
		output=$$(LUMEN_HEADLESS=1 timeout 3 ./target/release/lumen {} 2>&1); status=$$?; \
		if [ $$status = 124 ] || [ $$status = 0 ]; then echo "ok    {}"; \
		else echo "FAIL  {}"; echo "$$output"; exit 1; fi'

fmt:
	cargo fmt --all --check

lint:
	cargo clippy --workspace --all-targets -- -D warnings

# The engine on its own, so that it is tested with the features it is released with.
test:
	cargo test -p lumen -p lumen-cli -p lumen-tools
	cargo test -p studio -p studio-core

check: fmt lint test examples

clean:
	rm -rf target dist
