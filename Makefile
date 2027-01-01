.PHONY: all build-components build-cli test test-cargo test-viewer test-http test-fixture test-p3 test-p3-stream test-p3-stream-sync test-fuzz test-dialog run-fuzz run-dialog

# `start` of replay, fuzz and dialog is async (`proxy:recorder/start`), P3 guests may lift stackful
# exports, and hooked ones read thread.index. `make test ONE_BYTE_PAGE=1` tests with 1-byte-page
# memories.
WASMTIME_FLAGS = -W component-model-async=y,component-model-async-stackful=y,component-model-threading=y
ifeq ($(ONE_BYTE_PAGE),1)
INSTRUMENT_FLAGS = --one-byte-page-size
WASMTIME_FLAGS += -W custom-page-sizes=y
endif
INSTRUMENT = target/release/proxy-component instrument $(INSTRUMENT_FLAGS)
WASMTIME = wasmtime $(WASMTIME_FLAGS)

# Replays the trace on stdin.
REPLAY = $(WASMTIME) --invoke 'start()' composed.wasm
# `$(REPLAY_FAILS) X ARGS` checks that a replay of the trace X.out fails, with an error that
# `grep ARGS` finds. The timeout is for one that hangs, which prints no such error.
REPLAY_FAILS = replay_fails() { \
	trace=$$1; shift; \
	! timeout 60 $(REPLAY) < $$trace.out 2> $$trace.err && grep "$$@" $$trace.err; \
}; replay_fails

all: build-components build-cli
build-cli:
	cargo build --all-features --release
# The CLI embeds both regular and 1-byte-page builds of these components, and a Fastly
# (always 1-byte-page) build of the recorder for `instrument --fastly`. The gamma component
# holds Γ where no bundled recorder does (see docs/replay-labels.md).
build-components:
	cargo build -p debug -p recorder -p gamma-component --target wasm32-wasip2 --release
	cargo build -p debug -p recorder -p gamma-component --target wasm32-wasip2 --release --features debug/one-byte-page,recorder/one-byte-page,gamma-component/one-byte-page --target-dir target/one-byte-page
	for c in debug recorder gamma_component; do \
		cp target/wasm32-wasip2/release/$$c.wasm assets/$${c%_component}.wasm && \
		cp target/one-byte-page/wasm32-wasip2/release/$$c.wasm assets/$${c%_component}.one_byte_page.wasm || exit 1; \
	done
	cargo build -p recorder --target wasm32-wasip2 --release --features recorder/fastly,recorder/one-byte-page --target-dir target/fastly
	cp target/fastly/wasm32-wasip2/release/recorder.wasm assets/recorder.fastly.one_byte_page.wasm

# test-fuzz and test-dialog are not in the list until fuzz and dialog run on the runtime.
test: test-cargo test-viewer test-fixture test-p3 test-p3-stream test-p3-stream-sync test-http

# Snapshot tests of the generated sources, then the tests of the crates
test-cargo:
	cargo test
	cargo test -p gamma -p trace -p abi-instrument -p abi-proxy

# The trace viewer's model, and that it reads traces as the trace crate does: test-cargo checks the
# crate against crates/trace/samples, and this the viewer against the same files.
test-viewer:
	node trace-viewer/check.js

test-fuzz:
	$(MAKE) run-fuzz WASM=tests/calculator.wasm
	$(MAKE) run-fuzz WASM=tests/wasi_http.wasm
	# build-only test
	$(INSTRUMENT) -m fuzz tests/rust.wasm
	$(INSTRUMENT) -m fuzz tests/go.wasm
	$(INSTRUMENT) -m fuzz tests/python.wasm

# Records tests/wasi_http_p3.wasm under `wasmtime serve`, one request per route but /fetch,
# and replays the trace with no host.
HTTP_OUT = target/http
HTTP_HOST = 127.0.0.1
HTTP_PORT = 18081
# /echo is left out: it passes the request's trailers future back as the response's, so the
# relay would read its own other end (see Limits in docs/p3-thin-abi.md). `--no-logging-prefix`
# keeps `wasmtime serve` from prefixing each line a request prints with `stdout [N] :: `.
test-http:
	mkdir -p $(HTTP_OUT)
	$(INSTRUMENT) -m record tests/wasi_http_p3.wasm
	wasmtime serve $(WASMTIME_FLAGS) -S p3=y,cli=y --no-logging-prefix --addr $(HTTP_HOST):$(HTTP_PORT) composed.wasm > $(HTTP_OUT)/trace.out & echo $$! > $(HTTP_OUT)/serve.pid
	until nc -z $(HTTP_HOST) $(HTTP_PORT); do \
		kill -0 $$(cat $(HTTP_OUT)/serve.pid) 2>/dev/null || exit 1; \
		sleep 1; \
	done
	curl -sf http://$(HTTP_HOST):$(HTTP_PORT)/ | grep -q '^routes:' && \
	curl -sf 'http://$(HTTP_HOST):$(HTTP_PORT)/wait?ms=10' > /dev/null && \
	curl -sf http://$(HTTP_HOST):$(HTTP_PORT)/random > /dev/null; \
	status=$$?; kill $$(cat $(HTTP_OUT)/serve.pid); exit $$status
	$(INSTRUMENT) -m replay tests/wasi_http_p3.wasm
	$(REPLAY) < $(HTTP_OUT)/trace.out
	# The guest discarded the response future. The host can take the reader's
	# drop notification and drop its writer without attempting the write.
	sed '/"Host":"#future-2".*"HostWrite"/d; /"Host":"#future-2".*"HostDone"/d' crates/trace/samples/http.trace > $(HTTP_OUT)/unwritten.out
	$(REPLAY) < $(HTTP_OUT)/unwritten.out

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
	# Γ records the underlying labels even for borrowed arguments.
	grep -Fq '"effects":[{"Bind":"#session-1"}],"ExportRet"' $(FIXTURE_OUT)/trace.out
	grep -Fq '"effects":[{"Borrow":"#counter-1"},{"Move":"#counter-2"}],"Call"' $(FIXTURE_OUT)/trace.out
	grep -Fq '"effects":[{"Borrow":"#session-2"}],"Export"' $(FIXTURE_OUT)/trace.out
	# the host's drops of the guest's resources: two sessions and a tally counter
	grep -c '"HostDrop"' $(FIXTURE_OUT)/trace.out | grep -qx 3
	$(INSTRUMENT) -m replay $(FIXTURE_WASM)/proxy_guest.wasm
	$(REPLAY) < $(FIXTURE_OUT)/trace.out
	# The host calls a method of a session, lends one to `peek`, and moves one back to `end`.
	grep -q '"test:guest/api/session@0.1.0.name","args":\["#borrow-session-' $(FIXTURE_OUT)/trace.out
	grep -q '"test:guest/api@0.1.0.peek","args":\["#borrow-session-' $(FIXTURE_OUT)/trace.out
	grep -q '"test:guest/api@0.1.0.end","args":\["#session-' $(FIXTURE_OUT)/trace.out
	# Labels are names, not handle numbers: rename them all, reusing `a`, `b` and `d` after their
	# bindings end, and `c`, a host counter's, for the guest's counter, and the trace still
	# replays (see docs/replay-labels.md).
	sed -E -e 's/#(borrow-)?counter-1"/#\1a"/g; s/#(borrow-)?counter-2"/#\1b"/g; s/#(borrow-)?counter-3"/#\1b"/g' \
	    -e 's/#(borrow-)?counter-4"/#\1a"/g; s/#(borrow-)?counter-5"/#\1c"/g; s/#(borrow-)?counter-6"/#\1d"/g' \
	    -e 's/#(borrow-)?counter-7"/#\1d"/g; s/#(borrow-)?session-1"/#\1s"/g; s/#(borrow-)?session-2"/#\1t"/g' \
	    -e 's/#(borrow-)?session-3"/#\1u"/g; s/#(borrow-)?counter-8"/#\1c"/g' \
	    $(FIXTURE_OUT)/trace.out > $(FIXTURE_OUT)/renamed.out
	! grep -q '#counter-\|#session-\|#borrow-counter-\|#borrow-session-' $(FIXTURE_OUT)/renamed.out
	$(REPLAY) < $(FIXTURE_OUT)/renamed.out
	# The guest's `counter` and the host's have the same short name, and are live at once:
	# labels and types tell them apart.
	grep -A1 '"Export":{"method":"new test:guest/tally/counter@0.1.0"' $(FIXTURE_OUT)/trace.out | grep -q '"ExportRet":{"ret":"#counter-'
	sed -e 's/tally\/counter@0.1.0.get","args":\["#borrow-counter-8"/tally\/counter@0.1.0.get","args":["#borrow-counter-4"/' \
	    $(FIXTURE_OUT)/trace.out > $(FIXTURE_OUT)/swapped.out
	$(REPLAY_FAILS) $(FIXTURE_OUT)/swapped -q '#counter-4 is bound at test:host/types@0.1.0.counter (the host.s), used at test:guest/tally@0.1.0.counter (the guest.s)'
	# A session moved back to the guest is no longer the host's to drop.
	sed -e 's/"HostDrop":"#session-1"/"HostDrop":"#session-3"/' \
	    $(FIXTURE_OUT)/trace.out > $(FIXTURE_OUT)/moved.out
	$(REPLAY_FAILS) $(FIXTURE_OUT)/moved -q '#session-3 is not bound'
	# The host lends a counter to `run`, which record can't produce: a trace by hand. `#c` is lent
	# in two calls, and `#t` reused.
	$(REPLAY) < $(FIXTURE)/lend.trace
	# A label bound twice while live is rejected: the host returns `#c` while it lends `#c`.
	sed -e '14s/ok(#t)/ok(#c)/' $(FIXTURE)/lend.trace > $(FIXTURE_OUT)/bound-twice.out
	$(REPLAY_FAILS) $(FIXTURE_OUT)/bound-twice -q '#c is already bound'
	$(INSTRUMENT) -m replay --use-host-recorder $(FIXTURE_WASM)/proxy_guest.wasm
	target/release/proxy-component run composed.wasm --invoke 'start()' --trace $(FIXTURE_OUT)/trace.out

# Records and replays tests/fixtures/p3-stream/guest.wat, which passes streams and futures to
# and from the host of host.wat (see the comment at its top). In the record, every end that
# crosses gets a relay, whose lines are the outside's side of it. The replay has no host: a mock
# of the host's end of each does the trace's lines.
P3S = tests/fixtures/p3-stream
P3S_OUT = target/p3-stream
# The same guest with synchronous guest copies. The host and driver stay async.
test-p3-stream-sync: WASMTIME_FLAGS += -W component-model-more-async-builtins=y
test-p3-stream-sync:
	mkdir -p $(P3S_OUT)
	for f in host driver; do wasm-tools parse $(P3S)/$$f.wat -o $(P3S_OUT)/$$f.wasm || exit 1; done
	sed -E '/canon (stream|future)\.(read|write) /s/ async / /' $(P3S)/guest.wat > $(P3S_OUT)/sync.wat
	wasm-tools parse $(P3S_OUT)/sync.wat -o $(P3S_OUT)/sync.wasm
	$(INSTRUMENT) -m record $(P3S_OUT)/sync.wasm
	wac compose $(P3S)/compose.wac -d test:host=$(P3S_OUT)/host.wasm -d test:main=composed.wasm -d test:driver=$(P3S_OUT)/driver.wasm -o $(P3S_OUT)/record-sync.wasm
	timeout 60 $(WASMTIME) --invoke 'run()' $(P3S_OUT)/record-sync.wasm > $(P3S_OUT)/record-sync.out
	grep -qx '(12, 10, 70, 15, 21, 48)' $(P3S_OUT)/record-sync.out
	grep '^{' $(P3S_OUT)/record-sync.out > $(P3S_OUT)/sync.out
	grep -q '"ReadStart":{"end":"@0:[0-9]*","len":64}' $(P3S_OUT)/sync.out
	grep -q '"ReadStart":{"end":"@0:[0-9]*","len":null}' $(P3S_OUT)/sync.out
	grep -q '"WriteStart":{"end":"@0:[0-9]*","len":4}' $(P3S_OUT)/sync.out
	$(INSTRUMENT) -m replay $(P3S_OUT)/sync.wasm
	timeout 60 $(REPLAY) < $(P3S_OUT)/sync.out
	timeout 60 $(REPLAY) < crates/trace/samples/sync.trace
	# Completion inside the copy is still checked against the transfer.
	sed -e 's/{"side":{"Host":"#stream-1"},"HostDone":{"count":3,/{"side":{"Host":"#stream-1"},"HostDone":{"count":2,/' $(P3S_OUT)/sync.out > $(P3S_OUT)/sync-count.out
	$(REPLAY_FAILS) $(P3S_OUT)/sync-count -q 'the run has {"side":{"Host":"#stream-1"},"HostDone":{"count":3,'

test-p3-stream:
	mkdir -p $(P3S_OUT)
	for f in guest host driver; do wasm-tools parse $(P3S)/$$f.wat -o $(P3S_OUT)/$$f.wasm || exit 1; done
	# The driver's results without the proxies, which the record must match
	wac compose $(P3S)/compose.wac -d test:host=$(P3S_OUT)/host.wasm -d test:main=$(P3S_OUT)/guest.wasm -d test:driver=$(P3S_OUT)/driver.wasm -o $(P3S_OUT)/plain.wasm
	$(WASMTIME) --invoke 'run()' $(P3S_OUT)/plain.wasm | grep -qx '(12, 10, 70, 15, 21, 49)'
	$(INSTRUMENT) -m record $(P3S_OUT)/guest.wasm
	wac compose $(P3S)/compose.wac -d test:host=$(P3S_OUT)/host.wasm -d test:main=composed.wasm -d test:driver=$(P3S_OUT)/driver.wasm -o $(P3S_OUT)/record.wasm
	$(WASMTIME) --invoke 'run()' $(P3S_OUT)/record.wasm > $(P3S_OUT)/record.out
	tail -1 $(P3S_OUT)/record.out | grep -qx '(12, 10, 70, 15, 21, 49)'
	grep '^{' $(P3S_OUT)/record.out > $(P3S_OUT)/trace.out
	! grep -Eq '"(Read|Write)Start"' $(P3S_OUT)/trace.out
	# A stream the host makes: its relay's writes to the guest, which reads them, and its drop
	grep -q '"Ret":{"subtask":"#subtask-1","ret":"#stream-1"' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Host":"#stream-1"},"HostWrite":{"items":"\[1, 2, 3\]"}' $(P3S_OUT)/trace.out
	grep -q '"WaitableSetWaitRet":{"source":"@0:1","event":{"StreamRead":{"count":3,"result":"Completed"}}}' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Host":"#stream-1"},"HostWritableDrop":null' $(P3S_OUT)/trace.out
	# The second stream's end gets the first one's handle
	grep -q '{"side":{"Host":"#stream-2"},"HostWrite":{"items":"\[1, 2, 3\]"}' $(P3S_OUT)/trace.out
	# A stream the guest makes and sends: its relay reads the guest's writes, then its drop
	grep -q '"effects":\[{"Readable":"#stream-3"}\],"Call":{.*"args":\["#stream-3"\]' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Host":"#stream-3"},"HostDone":{"count":4,"items":"\[1, 2, 3, 4\]","result":"Completed"}' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Host":"#stream-3"},"HostDone":{"count":0,"items":"\[\]","result":"Dropped"}' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Host":"#stream-3"},"HostReadableDrop":null' $(P3S_OUT)/trace.out
	# The guest's own write, which blocks until the relay reads it, meets the stream it sent,
	# the one stream whose writable end is in the guest
	grep -q '{"side":{"Guest":"#task-2"},"effects":\[{"Readable":"#stream-3"}\],"Write":{"end":"@0:2","len":4,"result":"Blocked"}' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Guest":"#task-2"},"effects":\[{"Readable":"#stream-3"}\],"set":"#set-[0-9]*","WaitableSetWaitRet":{"source":"@0:2","event":{"StreamWrite":{"count":4,"result":"Completed"}}}' $(P3S_OUT)/trace.out
	# A read of a future meets the futures alone
	grep -q '{"side":{"Guest":"#task-3"},"effects":\[{"Writable":"#future-1"}\],"Read":{"end":"@0:1","len":null,"result":"Blocked"}' $(P3S_OUT)/trace.out
	# A future the host resolves
	grep -q '{"side":{"Host":"#future-1"},"HostWrite":{"items":"\[70\]"}' $(P3S_OUT)/trace.out
	# A stream the caller passes to an export, which the exports proxy hands to a relay
	grep -q '"effects":\[{"Writable":"#stream-4"}\],"Export":{"method":"test:p3s/api.count","args":\["#stream-4"\]}' $(P3S_OUT)/trace.out
	grep -q '{"side":{"Host":"#stream-4"},"HostWrite":{"items":"\[1, 2, 3, 4, 5\]"}' $(P3S_OUT)/trace.out
	# A stream an export returns, which the guest writes after it returned: the return hands the
	# host its end, so it meets the stream
	grep -q '{"side":{"Host":"#task-5"},"effects":\[{"Readable":"#stream-5"}\],"ExportRet":{"ret":"#stream-5"' $(P3S_OUT)/trace.out
	# A cancel of a read that the host's bytes reached first returns them, and the host's drop
	grep -q '"CancelRead":{"end":"@0:2","result":{"Copied":{"count":3,"result":"Dropped"}}}' $(P3S_OUT)/trace.out
	$(INSTRUMENT) -m replay $(P3S_OUT)/guest.wasm
	$(REPLAY) < $(P3S_OUT)/trace.out
	# The checked-in sample must also replay against the current guest hooks.
	$(REPLAY) < crates/trace/samples/streams.trace
	# A blocked write can complete before peek drops its reader or include the drop.
	# In count, collect the first 64 bytes and retry the remaining six.
	$(REPLAY) < $(P3S)/host-write.trace
	# Also let one pending write span both guest reads before collection.
	sed -e '/"HostDone":{"count":64,/{N;d;}' -e 's/"HostDone":{"count":6,/"HostDone":{"count":70,/' $(P3S)/host-write.trace > $(P3S_OUT)/long-write.out
	$(REPLAY) < $(P3S_OUT)/long-write.out
	sed -n '/#stream-1.*HostDone/{s/Completed/Dropped/;h;d;}; /#stream-1.*HostWritableDrop/{H;d;}; p; /#stream-1.*GuestReadableDrop/{x;p;}' $(P3S)/host-write.trace > $(P3S_OUT)/reader-drop.out
	$(REPLAY) < $(P3S_OUT)/reader-drop.out
	# Cancel blocked host copies before the guest copies, then retry with the recorded data.
	sed -f $(P3S)/host-cancel.sed $(P3S_OUT)/trace.out > $(P3S_OUT)/host-cancel.out
	test "$$(grep -c '"HostDone":.*"Cancelled"' $(P3S_OUT)/host-cancel.out)" = 3
	$(REPLAY) < $(P3S_OUT)/host-cancel.out
	# Cancellation cannot undo a completed copy.
	sed '/"Host":"#future-1".*"HostDone"/s/"count":1,"items":null,"result":"Completed"/"count":0,"items":null,"result":"Cancelled"/' $(P3S_OUT)/trace.out > $(P3S_OUT)/late-cancel.out
	$(REPLAY_FAILS) $(P3S_OUT)/late-cancel -q 'the run has {"side":{"Host":"#future-1"},"HostDone":{"count":1,"items":null,"result":"Completed"}'
	# A future writer still cannot close unwritten while resolve waits for the value.
	sed '/"Host":"#future-1".*"HostWrite"/d; /"Host":"#future-1".*"HostDone"/d' $(P3S_OUT)/trace.out > $(P3S_OUT)/unwritten.out
	$(REPLAY_FAILS) $(P3S_OUT)/unwritten -q 'cannot drop future write end without first writing a value'
	# Dropping the opposite end of the same pair is a different action.
	sed 's/"HostWritableDrop"/"HostReadableDrop"/' $(P3S_OUT)/trace.out > $(P3S_OUT)/wrong-end.out
	$(REPLAY_FAILS) $(P3S_OUT)/wrong-end -q 'HostReadableDrop'
	# The host's writes are the guest's input ...
	sed -e 's/{"side":{"Host":"#stream-1"},"HostWrite":{"items":"\[1, 2, 3\]"}/{"side":{"Host":"#stream-1"},"HostWrite":{"items":"[1, 2, 4]"}/' $(P3S_OUT)/trace.out > $(P3S_OUT)/write.out
	$(REPLAY_FAILS) $(P3S_OUT)/write -qx 'expected 12, the guest sent 13'
	# ... and what the host reads, and how many items the guest takes, are checked
	sed -e 's/"items":"\[1, 2, 3, 4\]"/"items":"[1, 2, 3, 5]"/' $(P3S_OUT)/trace.out > $(P3S_OUT)/read.out
	$(REPLAY_FAILS) $(P3S_OUT)/read -q 'the run has {"side":{"Host":"#stream-3"},"HostDone":{"count":4,"items":"\[1, 2, 3, 4\]"'
	sed -e 's/{"side":{"Host":"#stream-1"},"HostDone":{"count":3,/{"side":{"Host":"#stream-1"},"HostDone":{"count":2,/' $(P3S_OUT)/trace.out > $(P3S_OUT)/count.out
	$(REPLAY_FAILS) $(P3S_OUT)/count -q 'the run has {"side":{"Host":"#stream-1"},"HostDone":{"count":3,'
	# ... and so is what the guest's own copies return
	sed -e 's/"Write":{"end":"@0:2","len":4,"result":"Blocked"}/"Write":{"end":"@0:2","len":4,"result":{"Copied":{"count":4,"result":"Completed"}}}/' $(P3S_OUT)/trace.out > $(P3S_OUT)/copy.out
	$(REPLAY_FAILS) $(P3S_OUT)/copy -q 'the run has {"side":{"Guest":"#task-2"},"Write":{"end":"@0:2","len":4,"result":"Blocked"}}'
	# A replay orders lines by the ends they meet, from the trace, and doesn't check them
	sed -e 's/"effects":\[{"Readable":"#stream-3"}\],"Write"/"effects":[{"Readable":"#stream-2"}],"Write"/' $(P3S_OUT)/trace.out > $(P3S_OUT)/effects.out
	$(REPLAY) < $(P3S_OUT)/effects.out
	# Without the handoff effect, the host's lines on the stream would come before the return, when the
	# replay has no mock of its end yet
	sed -e 's/"effects":\[{"Readable":"#stream-5"}\],"ExportRet"/"ExportRet"/' $(P3S_OUT)/trace.out > $(P3S_OUT)/handed.out
	$(REPLAY_FAILS) $(P3S_OUT)/handed -q 'the trace has the host use #stream-5, which is no end the guest shares'
	# A replay does the host's lines a cancel meets before it, so its count is checked
	sed -e 's/"CancelRead":{"end":"@0:2","result":{"Copied":{"count":3,/"CancelRead":{"end":"@0:2","result":{"Copied":{"count":2,/' $(P3S_OUT)/trace.out > $(P3S_OUT)/cancel.out
	$(REPLAY_FAILS) $(P3S_OUT)/cancel -q 'the run has {"side":{"Guest":"#task-6"},"CancelRead":{"end":"@0:2","result":{"Copied":{"count":3,"result":"Dropped"}}}}'

# Records and replays tests/fixtures/p3/guest.wat, a P3 guest with overlapping async exports
# over an async import, between the host of host.wat and the driver of driver.wat (see
# compose.wac), on stock Wasmtime. The replay has no host: the trace answers every call.
P3 = tests/fixtures/p3
P3_OUT = target/p3
test-p3:
	mkdir -p $(P3_OUT)
	for f in guest host driver; do wasm-tools parse $(P3)/$$f.wat -o $(P3_OUT)/$$f.wasm || exit 1; done
	$(INSTRUMENT) -m record $(P3_OUT)/guest.wasm
	wac compose $(P3)/compose.wac -d test:host=$(P3_OUT)/host.wasm -d test:main=composed.wasm -d test:driver=$(P3_OUT)/driver.wasm -o $(P3_OUT)/record.wasm
	$(WASMTIME) --invoke 'run()' $(P3_OUT)/record.wasm > $(P3_OUT)/record.out
	# The driver's results, the same as without the proxies, after the trace
	tail -1 $(P3_OUT)/record.out | grep -qx '(1020, 1040, 1050, 1030, 8, 1091, 10, 20, 30, 40, 50, 4, 1130)'
	grep '^{' $(P3_OUT)/record.out > $(P3_OUT)/trace.out
	# A result at once, one delivered by a wait, one the caller blocked for, and a poll that hits
	grep -q '"Ret":{"subtask":"#subtask-1","ret":"10"},"at":[0-9]*,"overhead":[0-9]*}' $(P3_OUT)/trace.out
	grep -q '"WaitableSetWaitStart":null' $(P3_OUT)/trace.out
	grep -q '"WaitableSetWaitRet":{"source":"#subtask-2","event":{"Subtask":{"ret":"1010"}}}' $(P3_OUT)/trace.out
	grep -q '"Ret":{"subtask":"#subtask-6","ret":"1030"}' $(P3_OUT)/trace.out
	grep -q '"WaitableSetPoll":{"source":"#subtask-7"' $(P3_OUT)/trace.out
	# A callback-lifted task's wait: its callback code, then the callback with the event
	grep -q '"CallbackCode":"Wait"' $(P3_OUT)/trace.out
	grep -q '"Callback":{"source":"#subtask-5"' $(P3_OUT)/trace.out
	# The host's counter given to an export, lent on to an import, and dropped by the guest
	grep -q '"Export":{"method":"test:p3/api.keep","args":\["#counter-1"\]}' $(P3_OUT)/trace.out
	grep -q '"method":"test:p3/host.read","args":\["#borrow-counter-1"\]' $(P3_OUT)/trace.out
	grep -q '"GuestDrop":"#counter-1"' $(P3_OUT)/trace.out
	# A counter the guest makes
	grep -q '"Ret":{"subtask":"#subtask-[0-9]*","ret":"#counter-4"' $(P3_OUT)/trace.out
	# Yield entry and resumption are distinct, including consecutive yields.
	grep -q '"ThreadYieldStart":null' $(P3_OUT)/trace.out
	test "$$(grep -c '"ThreadYieldStart":null' $(P3_OUT)/trace.out)" = "$$(grep -c '"ThreadYield":null' $(P3_OUT)/trace.out)"
	# A cancel that ends a pending call, and one that comes after the call returned
	grep -q '"SubtaskCancelStart":"#subtask-15"' $(P3_OUT)/trace.out
	grep -q '"SubtaskCancelStart":"#subtask-16"' $(P3_OUT)/trace.out
	grep -q '"SubtaskCancel":{"subtask":"#subtask-15","result":"CancelledBeforeReturned"}' $(P3_OUT)/trace.out
	grep -q '"SubtaskCancel":{"subtask":"#subtask-16","result":{"Returned":{"ret":"1130"}}},"at":[0-9]*,"overhead":[0-9]*,"called_at":[0-9]*,"returned_at":[0-9]*}' $(P3_OUT)/trace.out
	$(INSTRUMENT) -m replay $(P3_OUT)/guest.wasm
	$(REPLAY) < $(P3_OUT)/trace.out
	# A replay checks the guest's calls against the trace ...
	sed -e 's/"args":\["101"\]/"args":["102"]/' $(P3_OUT)/trace.out > $(P3_OUT)/args.out
	$(REPLAY_FAILS) $(P3_OUT)/args -qx 'expected 102, the guest sent 101'
	# ... and the guest's results, which depend on what the trace delivers
	sed -e 's/"ret":"1010"/"ret":"1011"/' $(P3_OUT)/trace.out > $(P3_OUT)/ret.out
	$(REPLAY_FAILS) $(P3_OUT)/ret -qx 'expected 1020, the guest sent 1021'
	# ... including whether a cancel came too late: then the replay delivers the call's result
	# first, so the guest's cancel returns RETURNED, and abort returns 2
	sed -e 's/"subtask":"#subtask-15","result":"CancelledBeforeReturned"/"subtask":"#subtask-15","result":{"Returned":{"ret":"1110"}}/' $(P3_OUT)/trace.out > $(P3_OUT)/late.out
	$(REPLAY_FAILS) $(P3_OUT)/late -qx 'expected 4, the guest sent 2'
	# Reject a different cancellation target before the cancel runs.
	sed 's/"SubtaskCancelStart":"#subtask-15"/"SubtaskCancelStart":"#subtask-16"/' $(P3_OUT)/trace.out > $(P3_OUT)/wrong-target.out
	$(REPLAY_FAILS) $(P3_OUT)/wrong-target -q 'the run has .*"SubtaskCancelStart":"#subtask-15"'
	# A trace with a line the run never reaches fails
	cp $(P3_OUT)/trace.out $(P3_OUT)/longer.out
	echo '{"side":{"Guest":"#task-1"},"ThreadYield":null}' >> $(P3_OUT)/longer.out
	$(REPLAY_FAILS) $(P3_OUT)/longer -q 'the run ended before the trace.s {"side":{"Guest":"#task-1"},"ThreadYield":null}'
	# A guest that waits where its trace has it do something else fails there: the wait's line
	# is written when it returns, which this trace would never let it do
	grep -v '"WaitableSetWaitRet":{"source":"#subtask-2"' $(P3_OUT)/trace.out > $(P3_OUT)/nowait.out
	$(REPLAY_FAILS) $(P3_OUT)/nowait -q 'the guest called waitable-set.wait, but the trace has'
	# Overlapping exports lent a borrow: #c is lent to task 1 and, once task 1 has returned, to
	# task 3, while #d is lent to task 2
	$(REPLAY) < $(P3)/lend.trace
	# Lending #c to task 3 before task 1 has returned fails
	sed -e '11,15d' $(P3)/lend.trace > $(P3_OUT)/twice.out
	sed -n '11,15p' $(P3)/lend.trace >> $(P3_OUT)/twice.out
	$(REPLAY_FAILS) $(P3_OUT)/twice -q '#c is already bound'

test-dialog:
	rm tests/composed.wasm || true
	for wasm in tests/*.wasm; do \
		$(MAKE) run-dialog WASM=$$wasm; \
	done

run-fuzz:
	$(INSTRUMENT) -m fuzz $(WASM)
	$(REPLAY) > target/fuzz.out
	# A fuzz session is a trace: replay it.
	$(INSTRUMENT) -m replay $(WASM)
	$(REPLAY) < target/fuzz.out

run-dialog:
	$(INSTRUMENT) -m dialog $(WASM)
	# build-only
	# target/release/proxy-component run composed.wasm --invoke 'start()'
