%global debug_package %{nil}

Name:           tri-clips
Version:        0.2.0
Release:        1%{?dist}
Summary:        Finds the good moments in game clips and lets you sort them
License:        MIT
URL:            https://github.com/glime32/tri-clips
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz

BuildRequires:  cargo >= 1.88
BuildRequires:  rust >= 1.88
BuildRequires:  gcc
Requires:       /usr/bin/ffmpeg
Requires:       /usr/bin/ffprobe
Requires:       /usr/bin/tesseract
Recommends:     xdg-utils

%description
Finds up to three good moments in each game clip from sound, picture movement
and on-screen text, then shows a local page to sort the clips one key at a time.

%prep
%autosetup

%build
cargo build --release --locked --offline

%check
cargo test --release --locked --offline

%install
install -Dm755 target/release/tri-clips %{buildroot}%{_bindir}/tri-clips

%files
%license LICENSE
%doc README.md README.fr.md
%{_bindir}/tri-clips

%changelog
* Sat Jan 02 2027 glime32 <205535516+glime32@users.noreply.github.com> - 0.2.0-1
- First package
