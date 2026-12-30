#!/usr/bin/env bash
# End-to-end test gate for the Linux/Rust port of HP2-Recompiled.
# Fails non-zero if any C POSIX test, Rust test, clippy, build, or live XBE boot check fails.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO"

echo "=== 0. C runtime and recompiled game ==="
ninja -C build-linux >/dev/null
ninja -C build-linux-gen >/dev/null

echo "=== 1. C POSIX runtime tests ==="
for t in adpcm_decode kernel_memory_posix memory_layout_posix nv2a_combiner nv2a_vsh; do
    ./build-linux-tests/"$t"/*test* >/dev/null
    echo "  PASS $t"
done

echo "=== 2. Rust unit tests ==="
cargo test --offline --manifest-path rust/Cargo.toml --workspace --quiet
cargo test --offline --manifest-path rust/Cargo.toml -p hp2-bin --features link-xboxrecomp --release --quiet

echo "=== 3. Rust clippy ==="
cargo clippy --offline --manifest-path rust/Cargo.toml --workspace --all-targets --quiet

echo "=== 4. Release build (linked to xboxrecomp + gen/*.c) ==="
cargo build --offline --manifest-path rust/Cargo.toml -p hp2-bin --features link-xboxrecomp --release --quiet

echo "=== 5. Live XBE headless boot test (12s, intro skip + input + framebuffer) ==="
OUT="$(HP2_INTRO_SKIP=1 HP2_AUTO_SKIP_TEST=1 HP2_HEADLESS_SECS=12 HP2_DUMP_FB=/tmp/hp2_gate.ppm ./rust/target/release/hp2-bin --headless 2>&1)"
if echo "$OUT" | grep -q "\[CRASH\]"; then
    echo "FAIL: guest crashed!" >&2
    echo "$OUT" | tail -n 30 >&2
    exit 1
fi
IO_LINE="$(echo "$OUT" | grep "\[HEADLESS\] io " || true)"
FB_LINE="$(echo "$OUT" | grep "\[HEADLESS\] fb " || true)"
echo "  $IO_LINE"
echo "  $FB_LINE"
echo "$OUT" | grep -E "\[APU\] Using XAudio2|\[XAPI\] XInputOpen|\[OVERLAY\] active" | head -n 5 || true
POLLS="$(echo "$IO_LINE" | sed -n 's/.*input_polls=\([0-9]*\).*/\1/p')"
FLIPS="$(echo "$FB_LINE" | sed -n 's/.*flips=\([0-9]*\).*/\1/p')"
PIXELS="$(echo "$FB_LINE" | sed -n 's/.*non_black_pixels=\([0-9]*\).*/\1/p')"
if [ -z "$POLLS" ] || [ "$POLLS" -le 0 ]; then
    echo "FAIL: expected input_polls > 0, got '${POLLS:-none}'" >&2
    exit 1
fi
if [ -z "$FLIPS" ] || [ "$FLIPS" -lt 10 ]; then
    echo "FAIL: expected >= 10 flips, got '${FLIPS:-none}'" >&2
    exit 1
fi
if [ -z "$PIXELS" ] || [ "$PIXELS" -lt 10000 ]; then
    echo "FAIL: expected non_black_pixels >= 10000, got '${PIXELS:-none}'" >&2
    exit 1
fi
echo "ALL TESTS PASSED (input_polls=$POLLS, flips=$FLIPS, non_black_pixels=$PIXELS)"
