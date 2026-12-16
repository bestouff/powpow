PKG     := powpow
VERSION := $(shell grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)".*/\1/')
ARCH    := amd64
DEB     := $(PKG)_$(VERSION)_$(ARCH).deb
PROD    := $(shell sed -n 's/^PROD_USER_SERVER=//p' .env | head -1)

# Docker image used for the build — Rust on Debian 13 (trixie)
RUST_IMAGE := rust:1.97-trixie

.PHONY: deb clean version-minor version-patch

deb: $(DEB)

$(DEB): target/release-trixie/powpow .env.example Makefile $(shell find pkg plan -type f)
	rm -rf _deb
	mkdir -p _deb/DEBIAN _deb/usr/sbin _deb/etc _deb/lib/systemd/system _deb/usr/share/powpow
	sed 's/@@PKG@@/$(PKG)/;s/@@VERSION@@/$(VERSION)/;s/@@ARCH@@/$(ARCH)/' pkg/control.in > _deb/DEBIAN/control
	echo /etc/powpow.conf > _deb/DEBIAN/conffiles
	cp pkg/postinst pkg/prerm pkg/postrm _deb/DEBIAN/
	chmod 755 _deb/DEBIAN/postinst _deb/DEBIAN/prerm _deb/DEBIAN/postrm
	cp target/release-trixie/powpow _deb/usr/sbin/powpow
	chmod 755 _deb/usr/sbin/powpow
	cp .env.example _deb/etc/powpow.conf
	chmod 640 _deb/etc/powpow.conf
	cp pkg/powpow.service _deb/lib/systemd/system/powpow.service
	chmod 644 _deb/lib/systemd/system/powpow.service
	cp -R plan _deb/usr/share/powpow/plan
	chmod -R u=rwX,go=rX _deb/usr/share/powpow/plan
	dpkg-deb --build --root-owner-group _deb $(DEB)
	rm -rf _deb
	@echo "Built $(DEB)"

target/release-trixie/powpow: Cargo.toml Cargo.lock Makefile $(shell find src static migrations -type f)
	mkdir -p target/release-trixie
	docker run --rm \
		-v "$(CURDIR)":/build \
		-w /build \
		$(RUST_IMAGE) \
		sh -c 'apt-get update && apt-get install -y cmake && cargo build --release --locked && cp target/release/powpow target/release-trixie/powpow'

clean:
	rm -rf _deb target/release-trixie $(PKG)_*.deb

deploy: deb
	scp $(DEB) $(PROD):
	ssh $(PROD) sudo dpkg -i $(DEB)

version-minor version-patch:
	@set -eu; \
	status=$$(git status --porcelain --untracked-files=all); \
	if [ -n "$$status" ]; then \
		echo "Commit or stash all changes, including untracked files, before bumping the version." >&2; \
		exit 1; \
	fi; \
	set -- $$(awk -F '[".]' '/^version = / {print $$2, $$3, $$4; exit}' Cargo.toml); \
	if [ "$@" = version-minor ]; then \
		version="$$1.$$(( $$2 + 1 )).0"; \
		release=$${version%.0}; \
	else \
		version="$$1.$$2.$$(( $$3 + 1 ))"; \
		release=$$version; \
	fi; \
	sed -i '/^\[package\]$$/,/^\[/{s/^version = ".*"$$/version = "'"$$version"'"/;}' Cargo.toml; \
	sed -i '/^name = "$(PKG)"$$/{n;s/^version = ".*"$$/version = "'"$$version"'"/;}' Cargo.lock; \
	git commit --only -m "release $$release" -- Cargo.toml Cargo.lock
