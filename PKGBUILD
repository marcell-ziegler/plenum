# Maintainer: Marcell Ziegler <marcell.ziegler.22@gmail.com>
# Fetch source from GitHub releases for marcell-ziegler/plenum
# This PKGBUILD expects the GitHub release tag to be "v<pkgver>".

pkgname=plenum
pkgver=1.1.1
pkgrel=1
pkgdesc="TUI speaker-queue for meetings"
arch=('any')
url="https://github.com/marcell-ziegler/plenum"
license=('MIT')
depends=('python' 'python-textual')
makedepends=('python-build' 'python-installer' 'python-wheel' 'python-hatchling')
source=("https://github.com/marcell-ziegler/plenum/archive/refs/tags/v${pkgver}.tar.gz")
sha256sums=('SKIP')

build() {
  cd "${srcdir}/${pkgname}-${pkgver}"
  python -m build --wheel --no-isolation
}

package() {
  cd "${srcdir}/${pkgname}-${pkgver}"
  python -m installer --destdir="${pkgdir}" dist/*.whl
  install -Dm644 LICENSE "${pkgdir}/usr/share/licenses/${pkgname}/LICENSE"
  install -Dm644 README.md "${pkgdir}/usr/share/doc/${pkgname}/README.md"
}
