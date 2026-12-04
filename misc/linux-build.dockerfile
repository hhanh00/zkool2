# Build environment for Linux releases. The base distro's glibc, libstdc++ and
# GLib headers set the minimum for every user, so changing it changes the limits
# in check-bundle-abi.sh. Flutter, Rust and fastforge come from the runner.
FROM ubuntu:22.04

RUN apt-get update \
  && apt-get install -y --no-install-recommends \
    build-essential ca-certificates clang cmake curl file git libgtk-3-dev \
    liblzma-dev libstdc++-12-dev libudev-dev locate ninja-build perl \
    pkg-config python3 unzip wget xz-utils zip \
  && rm -rf /var/lib/apt/lists/*

RUN wget -q -O /usr/local/lib/appimagetool \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$(uname -m).AppImage" \
  && chmod +x /usr/local/lib/appimagetool

# fastforge calls appimagetool with ARCH=x86_64 on every architecture, which
# gives aarch64 AppImages an x86_64 runtime that cannot start.
# It also copies the dependencies of the app's own libraries into the AppDir's
# usr/lib, which its AppRun puts ahead of the system's. The libstdc++ and
# libgcc_s it copies from this image are the oldest the app supports (see
# check-bundle-abi.sh), so the system's always suffice; ahead of them, they
# break system libraries that need newer ones: Mesa's EGL driver on Ubuntu
# 26.04 (through LLVM and libz3) fails to load and the app cannot start. The
# wrapper deletes them from the AppDir before packaging it.
RUN printf '%s\n' \
    '#!/bin/sh' \
    'for arg in "$@"; do' \
    '  if [ -d "$arg/usr/lib" ]; then rm -f "$arg/usr/lib/libstdc++.so.6" "$arg/usr/lib/libgcc_s.so.1"; fi' \
    'done' \
    'ARCH="$(uname -m)" exec /usr/local/lib/appimagetool "$@"' \
    > /usr/local/bin/appimagetool \
  && chmod +x /usr/local/bin/appimagetool
