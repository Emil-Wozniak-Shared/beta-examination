#!/usr/bin/env bash
# Build every release artifact on this Linux machine and publish them to a GitHub release.
#
#   scripts/release.sh                 build, then create release v<version> and upload
#   scripts/release.sh --draft         same, as a draft release (publish it on GitHub later)
#   scripts/release.sh --build-only    only build into dist/v<version>/
#   scripts/release.sh --skip linux,arch,windows   leave out some targets
#   scripts/release.sh --allow-dirty   allow uncommitted changes (build-only testing)
#
# The version is taken from the workspace Cargo.toml; the tag is v<version>. If the release
# already exists, the files are uploaded again (replacing ones with the same name).
#
# Artifacts (dist/v<version>/):
#   beta-examination_<v>_amd64.deb              Debian / Ubuntu      (built in Ubuntu 22.04)
#   beta-examination_<v>_x86_64.AppImage        any Linux            (built in Ubuntu 22.04)
#   beta-examination-<v>-1-x86_64.pkg.tar.zst   Arch Linux           (makepkg, same binary)
#   beta-cli-<v>-linux-x86_64.tar.gz            CLI for Linux
#   beta-examination-<v>-windows-x64.zip        Windows, portable    (cargo-xwin)
#   SHA256SUMS
#
# Needs: podman (or docker), makepkg (Arch), clang + lld, cargo-xwin, gh (logged in:
# `gh auth login`). The Linux build runs in an Ubuntu 22.04 container so the binaries need
# only glibc 2.35 and run on current Debian, Ubuntu, Fedora and Arch.
set -euo pipefail

cd "$(dirname "$0")/.."
root=$PWD

draft=() build_only=0 allow_dirty=0 skip=""
while [ $# -gt 0 ]; do
    case "$1" in
        --draft) draft=(--draft) ;;
        --build-only) build_only=1 ;;
        --allow-dirty) allow_dirty=1 ;;
        --skip) skip=",$2,"; shift ;;
        -h|--help) sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1 (see --help)" >&2; exit 2 ;;
    esac
    shift
done
wants() { [[ "$skip" != *",$1,"* ]]; }
step() { printf '\n==> %s\n' "$*"; }
die() { echo "error: $*" >&2; exit 1; }

version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
tag="v$version"
repo=Emil-Wozniak-Shared/beta-examination
dist="$root/dist/$tag"

# --- checks before spending time on builds -------------------------------------------------
if [ $allow_dirty = 0 ] && [ -n "$(git status --porcelain)" ]; then
    die "uncommitted changes; commit them first (or --allow-dirty with --build-only)"
fi
if [ $build_only = 0 ]; then
    [ $allow_dirty = 0 ] || die "--allow-dirty is only for --build-only"
    gh auth status -h github.com >/dev/null 2>&1 || die "gh is not logged in: run 'gh auth login'"
    git fetch -q origin
    [ -n "$(git branch -r --contains HEAD)" ] || die "HEAD is not pushed; run 'git push' first"
fi
engine=$(command -v podman || command -v docker || true)
if wants linux || wants arch; then [ -n "$engine" ] || die "podman or docker is needed"; fi
if wants arch; then command -v makepkg >/dev/null || die "makepkg is needed for the Arch package (or --skip arch)"; fi
if wants windows; then command -v cargo-xwin >/dev/null || die "cargo-xwin is needed (cargo install cargo-xwin --locked) or --skip windows"; fi

rm -rf "$dist"
mkdir -p "$dist"

# --- Linux: .deb, AppImage and binaries, in Ubuntu 22.04 ---------------------------------
if wants linux || wants arch; then
    step "Linux build (Ubuntu 22.04 container)"
    image=beta-examination-release:22.04
    "$engine" build -q -t "$image" -f scripts/release/Containerfile scripts/release >/dev/null
    "$engine" run --rm \
        -v "$root:/src" \
        -v beta-examination-target:/src/target \
        -v beta-examination-cargo:/opt/cargo/registry \
        -v "$dist:/out" \
        "$image" bash /src/scripts/release/build-linux.sh
    if wants linux; then
        tar czf "$dist/beta-cli-$version-linux-x86_64.tar.gz" -C "$dist/linux" beta-cli
    else
        rm -f "$dist"/*.deb "$dist"/*.AppImage
    fi
fi

# --- Arch Linux: pacman package of the same binary ---------------------------------------
if wants arch; then
    step "Arch package (makepkg)"
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    cp "$dist/linux/beta-examination" "$dist/linux/beta-cli" crates/beta-app/assets/icon.png \
        LICENSE-MIT LICENSE-APACHE NOTICE.md "$work/"
    cat > "$work/beta-examination.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Beta Examination
Comment=RIA log-logit evaluation of MicroBeta counter results
Exec=beta-examination %f
Icon=beta-examination
Categories=Science;Utility;
Terminal=false
EOF
    cat > "$work/PKGBUILD" <<EOF
pkgname=beta-examination
pkgver=$version
pkgrel=1
pkgdesc="RIA log-logit evaluation of MicroBeta counter results"
arch=('x86_64')
url="https://github.com/$repo"
license=('MIT OR Apache-2.0')
depends=('glibc' 'gcc-libs' 'fontconfig' 'freetype2' 'libxkbcommon')
options=('!strip' '!debug')
source=('beta-examination' 'beta-cli' 'icon.png' 'beta-examination.desktop'
        'LICENSE-MIT' 'LICENSE-APACHE' 'NOTICE.md')
sha256sums=('SKIP' 'SKIP' 'SKIP' 'SKIP' 'SKIP' 'SKIP' 'SKIP')

package() {
    install -Dm755 beta-examination "\$pkgdir/usr/bin/beta-examination"
    install -Dm755 beta-cli "\$pkgdir/usr/bin/beta-cli"
    install -Dm644 beta-examination.desktop "\$pkgdir/usr/share/applications/beta-examination.desktop"
    install -Dm644 icon.png "\$pkgdir/usr/share/icons/hicolor/256x256/apps/beta-examination.png"
    install -Dm644 -t "\$pkgdir/usr/share/licenses/\$pkgname" LICENSE-MIT LICENSE-APACHE NOTICE.md
}
EOF
    (cd "$work" && PKGDEST="$dist" makepkg -f --nodeps --noconfirm >/dev/null)
fi
rm -rf "$dist/linux"

# --- Windows: portable zip, cross-built with cargo-xwin -----------------------------------
if wants windows; then
    step "Windows build (cargo-xwin)"
    zip=$(scripts/package-windows.sh | tail -1)
    mv "$zip" "$dist/"
fi

# --- checksums ---------------------------------------------------------------------------
(cd "$dist" && sha256sum -- * > SHA256SUMS)
step "Artifacts in dist/$tag"
ls -lh "$dist" | tail -n +2

[ $build_only = 0 ] || exit 0

# --- publish -------------------------------------------------------------------------------
step "Publishing $tag to github.com/$repo"
files=("$dist"/*)
if gh release view "$tag" -R "$repo" >/dev/null 2>&1; then
    gh release upload "$tag" -R "$repo" --clobber "${files[@]}"
else
    gh release create "$tag" -R "$repo" "${draft[@]}" \
        --target "$(git rev-parse HEAD)" \
        --title "Beta Examination $version" \
        --generate-notes \
        "${files[@]}"
fi
gh release view "$tag" -R "$repo" --json url -q .url
