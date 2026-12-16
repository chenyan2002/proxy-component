.PHONY: all build-components build-cli test test-cargo test-record test-fixture test-fuzz test-dialog run-fuzz run-record run-dialog run-viceroy

# `make test ONE_BYTE_PAGE=1` tests with 1-byte-page memories
ifeq ($(ONE_BYTE_PAGE),1)
INSTRUMENT_FLAGS = --one-byte-page-size
WASMTIME_FLAGS = -W custom-page-sizes=y -W component-model-threading=y
endif
INSTRUMENT = target/release/proxy-component instrument $(INSTRUMENT_FLAGS)
WASMTIME = wasmtime $(WASMTIME_FLAGS)

all: build-components build-cli
build-cli:
	cargo build --all-features --release
# The CLI embeds both regular and 1-byte-page builds of these components, and a Fastly
# (always 1-byte-page) build of the recorder for `instrument --fastly`. The gamma component
# holds Γ where no bundled recorder does (see docs/replay-labels.md).
build-components:
	cargo build -p debug -p recorder -p gamma-component --target wasm32-wasip2 --release
	cargo build -p debug -p recorder -p gamma-component --target wasm32-wasip2 --release --features debug/one-byte-page,recorder/one-byte-page,gamma-component/one-byte-page --target-dir target/one-byte-page
	cp target/wasm32-wasip2/release/debug.wasm assets/debug.wasm
	cp target/wasm32-wasip2/release/recorder.wasm assets/recorder.wasm
	cp target/wasm32-wasip2/release/gamma_component.wasm assets/gamma.wasm
	cp target/one-byte-page/wasm32-wasip2/release/debug.wasm assets/debug.one_byte_page.wasm
	cp target/one-byte-page/wasm32-wasip2/release/recorder.wasm assets/recorder.one_byte_page.wasm
	cp target/one-byte-page/wasm32-wasip2/release/gamma_component.wasm assets/gamma.one_byte_page.wasm
	cargo build -p recorder --target wasm32-wasip2 --release --features recorder/fastly,recorder/one-byte-page --target-dir target/fastly
	cp target/fastly/wasm32-wasip2/release/recorder.wasm assets/recorder.fastly.one_byte_page.wasm

test: test-cargo test-fuzz test-record test-fixture test-dialog

# Snapshot tests of the generated sources
test-cargo:
	cargo test
	cargo test -p gamma -p trace -p abi-instrument

test-fuzz:
	$(MAKE) run-fuzz WASM=tests/calculator.wasm
	$(MAKE) run-fuzz WASM=tests/wasi_http.wasm
	# build-only test
	$(INSTRUMENT) -m fuzz tests/rust.wasm
	$(INSTRUMENT) -m fuzz tests/go.wasm
	$(INSTRUMENT) -m fuzz tests/python.wasm

test-record:
	$(MAKE) run-record WASM=tests/go.wasm
	$(MAKE) run-record WASM=tests/python.wasm
	$(MAKE) run-record WASM=tests/rust.wasm
	# test the same trace with a different wasm replay
	$(INSTRUMENT) -m replay tests/rust.debug.wasm
	$(WASMTIME) --invoke 'start()' composed.wasm < trace.out
	# build-only test
	$(INSTRUMENT) -m record tests/calculator.wasm
	$(INSTRUMENT) -m replay tests/calculator.wasm
	$(INSTRUMENT) -m record tests/wasi_http.wasm
	$(INSTRUMENT) -m replay tests/wasi_http.wasm

# Records and replays the main component of tests/fixtures/proxy-run/guest, whose resources are
# dropped by the guest and by the host, in a composition with a host and a driver (see compose.wac)
FIXTURE = tests/fixtures/proxy-run
FIXTURE_OUT = target/fixture
FIXTURE_WASM = $(FIXTURE_OUT)/wasm32-wasip2/release
test-fixture:
	for crate in guest host driver; do \
		cargo build --manifest-path $(FIXTURE)/$$crate/Cargo.toml --target wasm32-wasip2 --release --target-dir $(FIXTURE_OUT) || exit 1; \
	done
	$(INSTRUMENT) -m record $(FIXTURE_WASM)/proxy_guest.wasm
	wac compose $(FIXTURE)/compose.wac -d test:mockhost=$(FIXTURE_WASM)/proxy_host.wasm -d test:driver=$(FIXTURE_WASM)/proxy_driver.wasm -d test:main=composed.wasm -o $(FIXTURE_OUT)/record.wasm
	$(WASMTIME) --invoke 'run()' $(FIXTURE_OUT)/record.wasm > $(FIXTURE_OUT)/trace.out
	# the host's drops of the guest's resources: two sessions and a tally counter
	grep -c '"HostDrop"' $(FIXTURE_OUT)/trace.out | grep -qx 3
	$(INSTRUMENT) -m replay $(FIXTURE_WASM)/proxy_guest.wasm
	$(WASMTIME) --invoke 'start()' composed.wasm < $(FIXTURE_OUT)/trace.out
	# The host calls a method of a session, lends one to `peek`, and moves one back to `end`.
	grep -q '"test:guest/api/session@0.1.0.name","args":\["#borrow-session-' $(FIXTURE_OUT)/trace.out
	grep -q '"test:guest/api@0.1.0.peek","args":\["#borrow-session-' $(FIXTURE_OUT)/trace.out
	grep -q '"test:guest/api@0.1.0.end","args":\["#session-' $(FIXTURE_OUT)/trace.out
	# Labels are names, not handle numbers: rename them all, reusing `a`, `b` and `d` after their
	# bindings end, and `c`, a host counter's, for the guest's counter, and the trace still
	# replays (see docs/replay-labels.md).
	sed -E -e 's/#(borrow-)?counter-1"/#\1a"/g; s/#(borrow-)?counter-2"/#\1b"/g; s/#(borrow-)?counter-3"/#\1b"/g' \
	    -e 's/#(borrow-)?counter-5"/#\1a"/g; s/#(borrow-)?counter-7"/#\1c"/g; s/#(borrow-)?counter-8"/#\1d"/g' \
	    -e 's/#(borrow-)?counter-9"/#\1d"/g; s/#(borrow-)?session-4"/#\1s"/g; s/#(borrow-)?session-6"/#\1t"/g' \
	    -e 's/#(borrow-)?session-10"/#\1u"/g; s/#(borrow-)?counter-11"/#\1c"/g' \
	    $(FIXTURE_OUT)/trace.out > $(FIXTURE_OUT)/renamed.out
	! grep -q '#counter-\|#session-\|#borrow-counter-\|#borrow-session-' $(FIXTURE_OUT)/renamed.out
	$(WASMTIME) --invoke 'start()' composed.wasm < $(FIXTURE_OUT)/renamed.out
	# The guest's `counter` and the host's have the same short name, and are live at once:
	# labels and types tell them apart.
	grep -A1 '"Export":{"method":"new test:guest/tally/counter@0.1.0"' $(FIXTURE_OUT)/trace.out | grep -q '"ExportRet":{"ret":"#counter-'
	sed -e 's/tally\/counter@0.1.0.get","args":\["#borrow-counter-11"/tally\/counter@0.1.0.get","args":["#borrow-counter-5"/' \
	    $(FIXTURE_OUT)/trace.out > $(FIXTURE_OUT)/swapped.out
	! $(WASMTIME) --invoke 'start()' composed.wasm < $(FIXTURE_OUT)/swapped.out 2> $(FIXTURE_OUT)/swapped.err
	grep -q '#counter-5 is bound at test:host/types@0.1.0.counter (the host.s), used at test:guest/tally@0.1.0.counter (the guest.s)' $(FIXTURE_OUT)/swapped.err
	# A session moved back to the guest is no longer the host's to drop.
	sed -e 's/{"HostDrop":{"handle":"#session-4"}}/{"HostDrop":{"handle":"#session-10"}}/' \
	    $(FIXTURE_OUT)/trace.out > $(FIXTURE_OUT)/moved.out
	! $(WASMTIME) --invoke 'start()' composed.wasm < $(FIXTURE_OUT)/moved.out 2> $(FIXTURE_OUT)/moved.err
	grep -q '#session-10 is not bound' $(FIXTURE_OUT)/moved.err
	# The host lends a counter to `run`, which record can't produce: a trace by hand. `#c` is lent
	# in two calls, and `#t` reused.
	$(WASMTIME) --invoke 'start()' composed.wasm < $(FIXTURE)/lend.trace
	# A label bound twice while live is rejected: the host returns `#c` while it lends `#c`.
	sed -e '14s/ok(#t)/ok(#c)/' $(FIXTURE)/lend.trace > $(FIXTURE_OUT)/bound-twice.out
	! $(WASMTIME) --invoke 'start()' composed.wasm < $(FIXTURE_OUT)/bound-twice.out 2> $(FIXTURE_OUT)/bound-twice.err
	grep -q '#c is already bound' $(FIXTURE_OUT)/bound-twice.err
	$(INSTRUMENT) -m replay --use-host-recorder $(FIXTURE_WASM)/proxy_guest.wasm
	target/release/proxy-component run composed.wasm --invoke 'start()' --trace $(FIXTURE_OUT)/trace.out
	# Fuzz passes live sessions back to `end` and `peek`, and its session replays.
	$(MAKE) run-fuzz WASM=$(FIXTURE_WASM)/proxy_guest.wasm

test-dialog:
	rm tests/composed.wasm || true
	for wasm in tests/*.wasm; do \
		$(MAKE) run-dialog WASM=$$wasm; \
	done

run-fuzz:
	$(INSTRUMENT) -m fuzz $(WASM)
	$(WASMTIME) --invoke 'start()' composed.wasm > target/fuzz.out
	# A fuzz session is a trace: replay it.
	$(INSTRUMENT) -m replay $(WASM)
	$(WASMTIME) --invoke 'start()' composed.wasm < target/fuzz.out

run-record:
	$(INSTRUMENT) -m record $(WASM)
	$(MAKE) run-viceroy URL=localhost:7676
	$(INSTRUMENT) -m replay $(WASM)
	$(WASMTIME) --invoke 'start()' composed.wasm < trace.out
	# test host replay
	$(INSTRUMENT) -m replay --use-host-recorder $(WASM)
	target/release/proxy-component run composed.wasm --invoke 'start()' --trace trace.out

run-dialog:
	$(INSTRUMENT) -m dialog $(WASM)
	# build-only
	# target/release/proxy-component run composed.wasm --invoke 'start()'

run-viceroy:
	viceroy composed.wasm > trace.out & echo $$! > viceroy.pid
	until nc -z localhost 7676; do \
		kill -0 $$(cat viceroy.pid) 2>/dev/null || exit 1; \
		sleep 1; \
	done
	curl $(URL)
	kill $$(cat viceroy.pid) || true
	rm viceroy.pid
