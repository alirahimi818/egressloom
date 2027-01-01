#!/bin/sh
set -eu
cd target
mv egressloom_*.deb egressloom-linux-amd64.deb
mv egressloom-*.x86_64.rpm egressloom-linux-x86_64.rpm
version=$(./release/egressloom --version | cut -d' ' -f2)
deb=$(sha256sum egressloom-linux-amd64.deb)
rpm=$(sha256sum egressloom-linux-x86_64.rpm)
sed -e "s/@VERSION@/$version/" -e "s/@DEB@/${deb%% *}/" -e "s/@RPM@/${rpm%% *}/" \
    ../packaging/linux/install.sh > install.sh
bash -n install.sh
