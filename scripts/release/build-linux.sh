#!/usr/bin/env bash
# Runs inside the release container (see Containerfile and scripts/release.sh).
# /src = repository, /out = output folder on the host. target/ is a container volume, so the
# host's own target/release is never mixed with these glibc-2.35 binaries.
set -euo pipefail
cd /src

cargo build --release --locked -p beta-app -p beta-cli

# AppImage tools are AppImages themselves; there is no FUSE in the container.
export APPIMAGE_EXTRACT_AND_RUN=1
# cargo-packager downloads AppRun with mode 0744, which current appimagetool rejects (other
# users could not run the AppImage). Make the cached tools 0755 and retry once.
fix_appimage_cache() { chmod -f 755 "$HOME"/.cache/.cargo-packager/AppImage/* 2>/dev/null || true; }
package() { (cd crates/beta-app && cargo packager --release --formats deb,appimage --out-dir /tmp/packages); }
fix_appimage_cache
package || { fix_appimage_cache; package; }

mkdir -p /out/linux
cp /tmp/packages/*.deb /tmp/packages/*.AppImage /out/
cp target/release/beta-examination target/release/beta-cli /out/linux/
