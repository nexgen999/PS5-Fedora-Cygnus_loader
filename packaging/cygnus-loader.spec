Name:           cygnus-loader
Version:        @VERSION@
Release:        1%{?dist}
Summary:        Launcher and catalog browser for PS5 games (evoX CoreOS Pegasus Store)
License:        GPL-3.0-or-later
URL:            https://github.com/nexgen999/PS5-Fedora-Cygnus_loader
Source0:        %{name}-%{version}.tar.gz
ExclusiveArch:  x86_64

Requires:       webkit2gtk4.1
Requires:       gtk3
Requires:       librsvg2
Requires:       xdg-utils
Requires:       desktop-file-utils

%description
Cygnus Loader is a full-screen launcher and catalog browser for PS5 games on
Fedora. It reads the evoX CoreOS Pegasus Store export (light catalog by default,
full catalog on demand, incremental updates), downloads files with a complete
download manager, groups games, DLC and updates by titleId, keeps favorites and
history on disk and supports keyboard, gamepad and mouse. The interface is
Tauri 2 (Rust) with a web UI; download hosts are separate plugins.

%prep
%autosetup

%build
# Le binaire Tauri 2 (Rust) est déjà compilé dans l'archive.

%install
install -Dm0755 cygnus-loader-%{version}/cygnus-loader %{buildroot}%{_bindir}/cygnus-loader
install -d %{buildroot}%{_datadir}/applications
sed "s|^Exec=.*|Exec=%{_bindir}/cygnus-loader %U|" cygnus-loader-%{version}/cygnus-loader.desktop \
    > %{buildroot}%{_datadir}/applications/cygnus-loader.desktop
install -Dm0644 cygnus-loader-%{version}/LICENSE %{buildroot}%{_datadir}/licenses/%{name}/LICENSE
if [ -d cygnus-loader-%{version}/icons ]; then
    for size in 48 64 128 256 512; do
        if [ -f "cygnus-loader-%{version}/icons/${size}/cygnus-loader.png" ]; then
            install -Dm0644 "cygnus-loader-%{version}/icons/${size}/cygnus-loader.png" \
                "%{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps/cygnus-loader.png"
        fi
    done
    if [ -f cygnus-loader-%{version}/icons/cygnus-loader.svg ]; then
        install -Dm0644 cygnus-loader-%{version}/icons/cygnus-loader.svg \
            %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/cygnus-loader.svg
    fi
fi
if [ -d cygnus-loader-%{version}/dist ]; then
    install -d %{buildroot}%{_datadir}/%{name}
    cp -a cygnus-loader-%{version}/dist %{buildroot}%{_datadir}/%{name}/dist
fi

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/cygnus-loader.desktop || true

%files
%{_bindir}/cygnus-loader
%{_datadir}/applications/cygnus-loader.desktop
%{_datadir}/icons/hicolor/*/apps/cygnus-loader.*
%{_datadir}/%{name}
%license %{_datadir}/licenses/%{name}/LICENSE

%changelog
* Fri Jan 01 2027 nexgen999 <https://github.com/nexgen999> - @VERSION@-1
- First build of Cygnus Loader 0.0.1.
