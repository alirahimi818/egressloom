Name: egressloom
Version: %{app_version}
Release: %{app_release}
Summary: EgressLoom offline inspection and synthetic client checks
License: MIT
URL: https://github.com/alirahimi818/egressloom
%global debug_package %{nil}

%description
Local CLI preview. No system proxy, service or live provider protection.

%install
mkdir -p "%{buildroot}%{_prefix}"
cp -a "%{_topdir}/root/." "%{buildroot}%{_prefix}/"

%files
%{_bindir}/egressloom
%dir %{_docdir}/egressloom
%license %{_docdir}/egressloom/LICENSE
%doc %{_docdir}/egressloom/*.md
%{_datadir}/egressloom
%{_datadir}/applications/egressloom.desktop
%{_datadir}/icons/hicolor/scalable/apps/egressloom.svg
