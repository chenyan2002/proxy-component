#!/bin/bash
# Runs `wasmtime "$@"`, printing its output and saving it to the file `$1`, and exits with how
# the run ended:
#
#   0  it ran to the end;
#   2  the main component trapped, e.g. a guest's panic on an error the fuzzed host returned,
#      or its write to a stream whose reader the fuzzed host dropped, which is what fuzzing
#      finds, rather than a failure of the proxy;
#   1  anything else, a failure of the proxy: a trap in a generated component, which has no
#      name, or in the recorder, which reports the generated components' panics and replay's
#      divergences; or an error without a backtrace, e.g. "deadlock detected".
out=$1
shift
wasmtime "$@" 2>&1 | tee "$out"
[ "${PIPESTATUS[0]}" -eq 0 ] && exit 0
# The frames that trapped, the first two of the backtrace.
frames=$(grep -m1 -A2 "wasm backtrace:" "$out" | tail -n +2)
frame=$(echo "$frames" | head -n 1)
caller=$(echo "$frames" | tail -n +2 | head -n 1)
is_proxy() {
  case "$1" in
    "" | *"<unknown>!"* | *"recorder.wasm!"* | *"recorder.one_byte_page.wasm!"*) return 0 ;;
    *) return 1 ;;
  esac
}
# A canonical built-in that traps, e.g. `stream.write` after the reader was dropped, runs in an
# unnamed shim of the composition, as the generated components do: its caller is at fault.
case "$frame" in
  *"<unknown>!"*) is_proxy "$caller" && exit 1 || exit 2 ;;
esac
is_proxy "$frame" && exit 1 || exit 2
