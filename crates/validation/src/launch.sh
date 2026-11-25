#!/usr/bin/sh
set -eu
umask 077
/usr/bin/mkdir -m 1777 /tmp/.X11-unix
export __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json
export __GLX_VENDOR_LIBRARY_NAME=mesa
export GALLIUM_DRIVER=llvmpipe
export LIBGL_ALWAYS_SOFTWARE=1
export XDG_RUNTIME_DIR=/run
export SDL_VIDEO_DRIVER=x11
export SDL_VIDEO_FORCE_EGL=1
/usr/bin/Xvfb :91 -screen 0 1280x720x24 -nolisten tcp -noreset > /stage/xvfb.log 2>&1 &
display=$!
trap 'kill "$display" 2>/dev/null || true' EXIT HUP INT TERM
for tick in 1 2 3 4 5 6 7 8 9 10; do
    if [ -S /tmp/.X11-unix/X91 ]; then
        break
    fi
    kill -0 "$display"
    /usr/bin/sleep 1
done
test -S /tmp/.X11-unix/X91
export DISPLAY=:91
"$@" &
child=$!
trap 'kill "$child" "$display" 2>/dev/null || true' HUP INT TERM
status=0
wait "$child" || status=$?
kill "$display" 2>/dev/null || true
wait "$display" 2>/dev/null || true
exit "$status"
