#!/usr/bin/env bash
# Shared helpers for the release archive scripts (sourced, not executed).

# workspace_version: prints [workspace.package] version from Cargo.toml.
workspace_version() {
  sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p;}' Cargo.toml
}

# make_archive <target-triple> <staging-parent-dir> <name> <out-dir>
# Archives <staging-parent-dir>/<name>/ as <out-dir>/<name>.zip (Windows
# targets) or <name>.tar.gz (everything else), with <name>/ as the single
# top-level directory. tar archives record executable bits and root ownership.
make_archive() {
  local target="$1" parent="$2" name="$3" out="$4"
  ( cd "$parent"
    if [[ "$target" == *windows* ]]; then
      rm -f "${name}.zip"
      if command -v 7z >/dev/null 2>&1; then 7z a -tzip -bso0 -bsp0 "${name}.zip" "$name"
      elif command -v zip >/dev/null 2>&1; then zip -qr "${name}.zip" "$name"
      else
        # .NET writes '/' separators (unlike Compress-Archive on Windows PowerShell 5.1).
        local ps; ps="$(command -v pwsh || command -v powershell.exe)"
        "$ps" -NoProfile -NonInteractive -Command \
          "Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::CreateFromDirectory('$(cygpath -w "$PWD/$name")', '$(cygpath -w "$PWD/${name}.zip")', 'Optimal', \$true)"
      fi
      mv "${name}.zip" "$out/"
    else
      if tar --version 2>/dev/null | grep -q GNU; then
        tar --owner=0 --group=0 --numeric-owner -czf "${name}.tar.gz" "$name"
      else
        tar --uid 0 --gid 0 -czf "${name}.tar.gz" "$name"
      fi
      mv "${name}.tar.gz" "$out/"
    fi )
}

# exe_suffix <target-triple>: ".exe" for Windows targets, "" otherwise.
exe_suffix() { [[ "$1" == *windows* ]] && echo ".exe" || echo ""; }

# platform_id <target-triple>: the short platform name in release asset names (from 0.2.1;
# BUILD.md "Release assets"). Must agree with Platform::platform_id in jsonfmt-core.
platform_id() {
  case "$1" in
    x86_64-pc-windows-msvc) echo win-x64 ;;
    aarch64-pc-windows-msvc) echo win-arm64 ;;
    x86_64-unknown-linux-gnu) echo linux-x64 ;;
    aarch64-unknown-linux-gnu) echo linux-arm64 ;;
    x86_64-apple-darwin) echo osx-x64 ;;
    aarch64-apple-darwin) echo osx-arm64 ;;
    *) echo "no platform name for target $1" >&2; return 1 ;;
  esac
}
