# SPDX-License-Identifier: GPL-3.0-or-later

Name:       harbour-helsinking
Summary:    Tiny boats racing through Helsinki's waters
Version:    0.1.0
Release:    8
License:    GPLv3+
URL:        https://github.com/muhnschein/helsinking
Source0:    %{name}-%{version}.tar.bz2
ExclusiveArch: aarch64

BuildRequires: desktop-file-utils

Requires:   qml(Nemo.KeepAlive)

%define debug_package %{nil}
%define use_source_date_epoch_as_buildtime 1
%define clamp_mtime_to_source_date_epoch 1
%define _buildhost helsinking-build
%define __provides_exclude_from ^%{_datadir}/.*$

%description
A boat racing game made for the Jolla Phone. Tilt the phone to steer a tiny
jolla through the waves around Helsinki.

The game needs the positioning permission only to read the tilt sensor. It
never asks for your position, and it has no network access.

%prep
%setup -q -n %{name}-%{version}

%build
test -x prebuilt/harbour-helsinking || { echo "prebuilt/harbour-helsinking missing: run tools/ci/cross-build.sh" >&2; exit 1; }

%install
rm -rf %{buildroot}
install -D -m 0755 prebuilt/harbour-helsinking %{buildroot}%{_bindir}/%{name}
install -d %{buildroot}%{_datadir}/%{name}/qml
install -m 0644 qml/*.qml %{buildroot}%{_datadir}/%{name}/qml/
install -m 0644 LICENSE %{buildroot}%{_datadir}/%{name}/LICENSE
install -m 0644 crates/view/src/fonts/*-OFL.txt %{buildroot}%{_datadir}/%{name}/
for size in 86x86 108x108 128x128 172x172; do
    install -D -m 0644 icons/$size/%{name}.png %{buildroot}%{_datadir}/icons/hicolor/$size/apps/%{name}.png
done
install -D -m 0644 %{name}.desktop %{buildroot}%{_datadir}/applications/%{name}.desktop
desktop-file-validate %{buildroot}%{_datadir}/applications/%{name}.desktop || :

%files
%defattr(-,root,root,-)
%{_bindir}/%{name}
%{_datadir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/*/apps/%{name}.png
