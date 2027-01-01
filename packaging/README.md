# Native CLI previews

These are local, unsigned development builds, not the published portable
release. Build from the repository root with Make and the locked Rust
dependencies. Output goes to the Cargo target directory. The default
`make package` still creates the portable offline archive. No native preview
is attached automatically to a release.

## macOS

Run `make package FORMAT=pkg` on the target architecture with Apple pkgbuild.
The component package places the CLI in `/usr/local/bin/egressloom` and the
license and guides under `/usr/local/share/doc/egressloom`. Inspect a package
without installing it using `pkgutil --expand-full path/to/file.pkg unpacked`,
then run `unpacked/Payload/bin/egressloom self-test`. System installation
requires administrator privileges. This preview is not notarized. Do not
disable Gatekeeper. There is no bundled uninstaller yet.

## Linux

Build on a compatible target distribution. Use `make package FORMAT=deb`
with dpkg-deb and binutils, or `make package FORMAT=rpm` with rpmbuild.
Both provide `/usr/bin/egressloom`. Install one package using the system
package manager, for example `sudo apt install ./file.deb` or
`sudo dnf install ./file.rpm`. Remove with `sudo apt remove egressloom` or
`sudo dnf remove egressloom`. Do not mix package managers.

## Windows x64

Cross-build with `make package FORMAT=msi` on Linux. Install the Rust target
`x86_64-pc-windows-gnu`, MinGW-w64 x64 GCC, wixl and msitools first. The MSI
contains the offline CLI, not the POSIX client launcher. It installs per user
without changing PATH. In PowerShell:

    msiexec.exe /i .\file.msi /qn
    & "$env:LOCALAPPDATA\EgressLoom\egressloom.exe" self-test
    msiexec.exe /x .\file.msi /qn

Wait for Windows Installer to finish before invoking the next command. Use
Installed apps for interactive removal. The numeric installer version encodes
the prerelease order; use `egressloom --version` for the Cargo version.

## Ownership and scope

Check for an existing executable at the install location before trying a
system package. The packages do not set a system proxy, install a service,
enroll certificates or write [user settings](../docs/client-lifecycle.md).
An offline self-test is not proof of traffic protection. Use disposable
systems to validate upgrades and removal before wider deployment.
