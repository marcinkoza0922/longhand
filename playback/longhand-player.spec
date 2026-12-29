# Package the binary built with playback/Cargo.lock on the target distribution.
Name: longhand-player
Version: 0.1.0
Release: 2%{?dist}
Summary: Optional audio and video playback for Longhand
License: Apache-2.0
Source0: longhand-player
Source1: LICENSE
Requires: bubblewrap
Requires: pulseaudio-libs
Requires: gstreamer1 >= 1.22
Requires: gstreamer1-plugins-base
Requires: gstreamer1-plugins-good
Requires: gstreamer1-plugins-bad-free
Requires: gstreamer1-plugin-libav
Requires: gstreamer1-plugin-openh264
%global debug_package %{nil}

%description
Longhand launches this helper inside Bubblewrap to play local recordings.
Install the matching Longhand editor in %{_bindir}.

%install
install -Dm0755 %{SOURCE0} %{buildroot}%{_bindir}/longhand-player
install -Dm0644 %{SOURCE1} %{buildroot}%{_licensedir}/%{name}/LICENSE

%files
%{_bindir}/longhand-player
%license %{_licensedir}/%{name}/LICENSE
