#!/usr/bin/env bash
# Installs the Linux .deb in a clean Ubuntu 22.04 container (release.yml, Linux build job), so
# that only the package's declared Depends arrive; the build runner itself has the GUI
# libraries installed and would hide a missing dependency. Checks, in order:
#   1. apt installs the package with --no-install-recommends; both programs report a version;
#   2. every linked library resolves (ldd);
#   3. every library the GUI loads at run time with dlopen is present: the list is
#      linux_gui_libs in install.sh (scripts/test-install.sh keeps it equal to the Depends in
#      crates/jsonfmt-gui/Cargo.toml);
#   4. the GUI keeps running for 10 s under Xvfb (software rendering; no GPU in the container).
# Step 4 installs xvfb and xauth, which pull in some X11 libraries themselves; step 3 runs
# before that, so it sees only what the package brought.
# Needs Docker (preinstalled on GitHub's Ubuntu runners). CI only: pulls ubuntu:22.04.
# Usage: bash scripts/test-deb-clean.sh <path/to/package.deb>
set -euo pipefail
deb="$(cd "$(dirname "${1:?usage: test-deb-clean.sh <package.deb>}")" && pwd)/$(basename "$1")"
[[ -f "$deb" ]] || { echo "no such package: $deb" >&2; exit 1; }
repo="$(cd "$(dirname "$0")/.." && pwd)"
libs="$(sed -n 's/^linux_gui_libs="\(.*\)"$/\1/p' "$repo/install.sh" | tr ' ' '\n' | cut -d: -f1 | tr '\n' ' ')"
[[ -n "${libs// /}" ]] || { echo "linux_gui_libs not found in install.sh" >&2; exit 1; }
image="${DEB_TEST_IMAGE:-ubuntu:22.04}"

docker run --rm -v "$deb:/tmp/jsonfmt.deb:ro" -e DEBIAN_FRONTEND=noninteractive -e LIBS="$libs" "$image" bash -euo pipefail -c '
  echo "== 1. install with the declared dependencies only"
  apt-get update -qq
  apt-get install -y -qq --no-install-recommends /tmp/jsonfmt.deb >/dev/null
  dpkg-query -W -f "Depends: \${Depends}\n" "$(dpkg-deb -f /tmp/jsonfmt.deb Package)"
  jsonfmt --version
  jsonfmt-gui --version
  [ "$(printf "{\"b\":1,\"a\":2}" | jsonfmt minify --sort-keys)" = "{\"a\":2,\"b\":1}" ]
  echo "== 2. linked libraries"
  if ldd /usr/bin/jsonfmt-gui | grep "not found"; then echo "a linked library is missing"; exit 1; fi
  ldd /usr/bin/jsonfmt-gui
  echo "== 3. libraries loaded at run time"
  missing=0
  cache="$(ldconfig -p)" # read once (grep -q in a pipeline could fail it through SIGPIPE with pipefail)
  for so in $LIBS; do
    case "$cache" in
      *"$so "*) echo "found    $so" ;;
      *) echo "MISSING  $so (not brought in by the Depends)"; missing=1 ;;
    esac
  done
  [ "$missing" -eq 0 ] || exit 1
  echo "== 4. the GUI starts (Xvfb, software rendering)"
  apt-get install -y -qq --no-install-recommends xvfb xauth >/dev/null
  code=0; RUST_BACKTRACE=1 xvfb-run -a timeout 10 jsonfmt-gui >/tmp/gui.log 2>&1 || code=$?
  if [ "$code" -ne 124 ]; then echo "the GUI exited with $code before the timeout (101 = Rust panic)"; tail -60 /tmp/gui.log; exit 1; fi
  echo "the GUI kept running for 10 s"
'
echo "clean-container .deb test passed ($image)"
