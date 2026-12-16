#!/usr/bin/env bash
# Installs the Ubuntu packages the Linux release build and its checks need (task 1126), so the
# release workflow, CI and a local rehearsal use one list.
#   (no option)   GUI build libraries, Xvfb and the libraries winit loads at run time with
#                 dlopen (libxkbcommon-x11-0, libx11-xcb1: without them the GUI panics at start)
#   --container   also the tools a bare ubuntu:22.04 image lacks (compiler, curl, git, sudo,
#                 binutils for scripts/check-glibc.sh, file, xz); for the build container
# Runs apt-get directly as root (containers), otherwise through sudo (GitHub's runners).
# Usage: bash scripts/linux-build-deps.sh [--container]
set -euo pipefail
packages=(
  pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev
  libdbus-1-dev xvfb xauth libxkbcommon-x11-0 libx11-xcb1
)
case "${1:-}" in
  --container)
    packages+=(build-essential binutils ca-certificates curl git sudo file xz-utils) ;;
  "") ;;
  *) echo "usage: linux-build-deps.sh [--container]" >&2; exit 2 ;;
esac
as_root=()
[[ "$(id -u)" == 0 ]] || as_root=(sudo env DEBIAN_FRONTEND=noninteractive)
export DEBIAN_FRONTEND=noninteractive
# Same apt behaviour as the workflows' previous `apt-get install -y` lines (recommends included).
# A stalled mirror connection can hang apt without ever reaching its own timeouts, so every
# attempt has a hard time limit and is retried (3 attempts); the last failure still fails.
apt_opts=(-o Acquire::Retries=5 -o Acquire::http::Timeout=60 -o Acquire::https::Timeout=60)
apt_retry() { # <time limit in seconds> <apt-get arguments...>
  local limit="$1" attempt; shift
  for attempt in 1 2 3; do
    if ${as_root[@]+"${as_root[@]}"} timeout "$limit" apt-get "${apt_opts[@]}" "$@"; then return 0; fi
    echo "::warning::apt-get $1 failed or timed out (attempt $attempt of 3)" >&2
    sleep 10
  done
  echo "::error::apt-get $1 failed 3 times" >&2
  return 1
}
apt_retry 300 update -qq
apt_retry 900 install -y -qq "${packages[@]}"
