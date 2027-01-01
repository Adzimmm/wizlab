#!/usr/bin/env bash
# The C compiler for the libraries in C (libwebp). Zig names the system in its own way.
args=()
for a in "$@"; do
  case $a in --target=*) ;; *) args+=("$a");; esac
done
exec $WIZLAB_ZIG cc -target x86_64-windows-gnu "${args[@]}"
