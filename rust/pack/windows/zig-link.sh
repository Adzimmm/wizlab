#!/usr/bin/env bash
# Links WizLab.exe with zig, which brings its own Windows libraries. Called by cargo; see make_windows.sh.
[[ -n ${WIZLAB_LINK_LOG:-} ]] && printf "%q " "$@" > "$WIZLAB_LINK_LOG"
args=()
for a in "$@"; do
  case $a in
    -lgcc|-lgcc_eh|-lgcc_s|-lmsvcrt|-lmingwex|-lmingw32|-l:libpthread.a|-Wl,--disable-auto-image-base|-Wl,--dynamicbase) ;;
    # newer compilers ask for no C library here and name their own; Zig's is the one that is used
    -nolibc|--unwindlib=*|-Wl,-O1) ;;
    --target=*|-Wl,-Bdynamic|-Wl,-Bstatic) ;;
    -lwindows.*)
      for f in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/windows_x86_64_gnullvm-*/lib/lib"${a#-l}".a; do
        [[ -f $f ]] && args+=("$f") && break
      done;;
    *) args+=("$a");;
  esac
done
exec $WIZLAB_ZIG cc -target x86_64-windows-gnu "${args[@]}" -lunwind -L"$(dirname "$WIZLAB_MATH")" "$WIZLAB_MATH"
