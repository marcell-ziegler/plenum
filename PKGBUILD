# Maintainer: You <you@example.org>
# Fetch source from GitHub releases for marcell-ziegler/plenum
# This PKGBUILD expects the GitHub release tag to be either "v<pkgver>" or "<pkgver>".

pkgname=plenum
pkgver=1.1.0
pkgrel=1
pkgdesc="TUI speaker-queue for meetings"
arch=('x86_64' 'aarch64')
url="https://github.com/marcell-ziegler/plenum"
license=('MIT')
makedepends=('rust' 'cargo')
depends=()
# Try the common v-prefix tag URL. Ensure you have a release/tag matching v${pkgver}.
source=("https://github.com/marcell-ziegler/plenum/archive/refs/tags/v${pkgver}.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir"

  # GitHub tarballs usually extract to either "${pkgname}-${pkgver}" or "${pkgname}-v${pkgver}".
  if [ -d "${pkgname}-${pkgver}" ]; then
    cd "${pkgname}-${pkgver}"
  elif [ -d "${pkgname}-v${pkgver}" ]; then
    cd "${pkgname}-v${pkgver}"
  else
    for d in ${pkgname}-*; do
      if [ -d "$d" ]; then
        cd "$d"
        break
      fi
    done
  fi

  if [ "$(pwd)" = "$srcdir" ]; then
    echo "Source directory not found" >&2
    return 1
  fi

  # build release binary
  cargo build --release --locked
}

package() {
  cd "$srcdir"

  if [ -d "${pkgname}-${pkgver}" ]; then
    cd "${pkgname}-${pkgver}"
  elif [ -d "${pkgname}-v${pkgver}" ]; then
    cd "${pkgname}-v${pkgver}"
  else
    for d in ${pkgname}-*; do
      if [ -d "$d" ]; then
        cd "$d"
        break
      fi
    done
  fi

  if [ "$(pwd)" = "$srcdir" ]; then
    echo "Source directory not found" >&2
    return 1
  fi

  install -Dm755 "target/release/${pkgname}" "$pkgdir/usr/bin/${pkgname}"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/${pkgname}/LICENSE"
  if [ -f README.md ]; then
    install -Dm644 README.md "$pkgdir/usr/share/doc/${pkgname}/README.md"
  fi
}
