# Maintainer: You <you@example.org>
# This PKGBUILD expects a source tarball named "$pkgname-$pkgver.tar.gz"
# containing the project in a top-level folder named "$pkgname-$pkgver".
# Create such a tarball from the repo root before running `makepkg -si`:
#
# tar -czf plenum-0.1.0.tar.gz --exclude=target --exclude=.git --transform "s,^,plenum-0.1.0/," .

pkgname=plenum
pkgver=0.1.0
pkgrel=1
pkgdesc="TUI speaker-queue for meetings"
arch=('x86_64' 'aarch64')
license=('MIT')
makedepends=('rust')
depends=()
source=("${pkgname}-${pkgver}.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir/${pkgname}-${pkgver}"
  # build release binary
  cargo build --release --locked
}

package() {
  cd "$srcdir/${pkgname}-${pkgver}"

  install -Dm755 "target/release/${pkgname}" "$pkgdir/usr/bin/${pkgname}"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/${pkgname}/LICENSE"
  if [ -f README.md ]; then
    install -Dm644 README.md "$pkgdir/usr/share/doc/${pkgname}/README.md"
  fi
}
