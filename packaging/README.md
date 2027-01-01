# Desktop beta and CLI packages

The [beta release](https://github.com/alirahimi818/egressloom/releases/tag/v0.1.0-beta.2)
includes desktop installers and portable offline archives. Desktop entries open
a local HTML report in your browser, not a background firewall. No publisher
signature or notarization is provided. Verify SHA256SUMS before use; do not
override OS security warnings. Local builds require the locked Rust dependencies.
The default `make package` builds only the portable archive.

## macOS

Open the universal DMG, drag EgressLoom to Applications and eject the disk.
Move the app to Trash to remove it. The CLI is inside the bundle at
`/Applications/EgressLoom.app/Contents/MacOS/egressloom-cli`.
Build a host image with `make package FORMAT=dmg` and Apple command line tools.
Tagged builds combine Intel and Apple Silicon binaries.

For a separate CLI-only install, run `make package FORMAT=pkg` on the target architecture with Apple pkgbuild.
The component package places the CLI in `/usr/local/bin/egressloom` and the
license and guides under `/usr/local/share/doc/egressloom`. Inspect a package
without installing it using `pkgutil --expand-full path/to/file.pkg unpacked`,
then run `unpacked/Payload/bin/egressloom self-test`. System installation
requires administrator privileges. This preview is not notarized. Do not
disable Gatekeeper. There is no bundled uninstaller yet.

### Homebrew

Follow the [installation commands](../README.md#homebrew-on-macos).
The tap is this repository, not a separate Homebrew repository. Review
[the formula](../Formula/egressloom.rb) before trusting it. On older Homebrew
versions without `brew trust`, omit that line. The first build needs internet
access for the source archive, Rust and locked Cargo dependencies. Intel
systems without a Homebrew Rust bottle may need a long toolchain build.

The formula installs the Rust CLI on PATH and keeps the app in its own
prefix. It does not replace a copy installed from the DMG or change Gatekeeper.
If you also installed the CLI-only PKG, resolve any conflicting CLI path before
linking; do not overwrite unrelated executables.

```sh
brew test alirahimi818/egressloom/egressloom
brew update && brew upgrade alirahimi818/egressloom/egressloom
brew uninstall alirahimi818/egressloom/egressloom
brew untap alirahimi818/egressloom
```

Upgrade and removal are alternatives. Neither deletes your route settings.

## Linux

The release installer selects APT or DNF on x86_64, verifies the downloaded
package against its embedded SHA-256, then requests sudo for the package manager.
Use Ubuntu 24.04 or a compatible recent glibc system. A desktop session with
xdg-open is needed only for the panel. Remove with `sudo apt remove egressloom`
or `sudo dnf remove egressloom`.

Build on a compatible target distribution. Use `make package FORMAT=deb`
with dpkg-deb and binutils, or `make package FORMAT=rpm` with rpmbuild.
Both provide `/usr/bin/egressloom`. Install one package using the system
package manager, for example `sudo apt install ./file.deb` or
`sudo dnf install ./file.rpm`. Remove with `sudo apt remove egressloom` or
`sudo dnf remove egressloom`. Do not mix package managers.

## Windows x64

Run the setup EXE as a normal user and launch EgressLoom from Start.
The default CLI path is `%LOCALAPPDATA%\Programs\EgressLoom\egressloom.exe`.
Remove through Installed apps. The Windows build supports offline inspection,
not POSIX client launches. The release workflow compiles the EXE with Inno
Setup 6 and tests installation and removal on a disposable runner.

For the separate CLI-only MSI, cross-build with `make package FORMAT=msi` on Linux. Install the Rust target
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
