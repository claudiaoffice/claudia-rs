#!/usr/bin/env bash
# Prepares a VM once, as root, when Vagrant makes it: the Xfce desktop, which logs in by itself and opens Firefox on
# claudia; Firefox and Google Chrome; the toolchains that build claudia; and claudia's service (Taiga #1133).
#
# Usage (Vagrant runs it): system.sh OWN_ADDRESS OTHER_ADDRESS PAGE_PORT AUTHOR
set -euo pipefail

# This VM's address on the private network, which the other device dials, and the other VM's, which this one dials.
readonly own_address=$1
readonly other_address=$2
# The port the window's page is served on, local to the VM: 8765 in A and 8775 in B, so that the host can reach both.
readonly browser_port=$3
# Whose device this is: Ana's in A, Ben's in B, as the other VM's windows name the author of its carets and held words.
readonly author=$4

readonly user=vagrant
readonly home=/home/$user
readonly keyrings=/etc/apt/keyrings
export DEBIAN_FRONTEND=noninteractive

# The port other devices connect to: claudia's default.
readonly device_port=8766
# claudia's page in the window; `app` picks the app the start page creates and lists documents of, composes first.
readonly page="http://127.0.0.1:$browser_port/?app=composes"

add_package_sources() {
  apt-get update
  apt-get install -y ca-certificates curl gnupg
  install -d -m 0755 "$keyrings"

  # Firefox from Mozilla, as a deb: Ubuntu's own is a snap, which an autostarted session opens slowly.
  curl -fsSL https://packages.mozilla.org/apt/repo-signing-key.gpg -o "$keyrings/packages.mozilla.org.asc"
  echo "deb [signed-by=$keyrings/packages.mozilla.org.asc] https://packages.mozilla.org/apt mozilla main" \
    >/etc/apt/sources.list.d/mozilla.list
  # Mozilla's firefox wins over Ubuntu's package of the same name, which only installs the snap.
  printf 'Package: *\nPin: origin packages.mozilla.org\nPin-Priority: 1000\n' >/etc/apt/preferences.d/mozilla

  # Node 22, which the web build needs, on every Ubuntu release alike.
  curl -fsSL https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key | gpg --dearmor --yes -o "$keyrings/nodesource.gpg"
  echo "deb [signed-by=$keyrings/nodesource.gpg] https://deb.nodesource.com/node_22.x nodistro main" \
    >/etc/apt/sources.list.d/nodesource.list

  apt-get update
}

install_packages() {
  apt-get install -y --no-install-recommends \
    xorg xfce4 xfce4-terminal lightdm lightdm-gtk-greeter dbus-x11 \
    firefox nodejs build-essential pkg-config rsync nftables
  install_chrome
}

# Google's deb, which adds Google's package source itself, so Chrome is updated with the rest.
install_chrome() {
  local deb
  deb=$(mktemp --suffix=.deb)
  curl -fsSL https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb -o "$deb"
  apt-get install -y "$deb"
  rm -f "$deb"
}

# rustup only: the copy's rust-toolchain.toml installs the pinned toolchain at the first build.
install_rustup() {
  sudo -u "$user" -H sh -c \
    'curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none'
}

configure_desktop() {
  install -d /etc/lightdm/lightdm.conf.d
  cat >/etc/lightdm/lightdm.conf.d/50-claudia-autologin.conf <<EOF
[Seat:*]
autologin-user=$user
autologin-session=xfce
user-session=xfce
EOF
  systemctl set-default graphical.target

  # Waits for claudia, so that the window does not open on an error while claudia starts.
  cat >/usr/local/bin/open-claudia <<EOF
#!/bin/sh
for _ in \$(seq 120); do
  curl -fs -o /dev/null http://127.0.0.1:$browser_port/ && break
  sleep 1
done
exec firefox "$page"
EOF
  chmod 0755 /usr/local/bin/open-claudia

  install -d -o "$user" -g "$user" "$home/.config" "$home/.config/autostart"
  cat >"$home/.config/autostart/claudia.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=claudia
Exec=/usr/local/bin/open-claudia
EOF
  chown "$user:$user" "$home/.config/autostart/claudia.desktop"
}

# No first-run pages and no questions, so the window shows claudia's page and nothing over it. SkipTermsOfUse accepts
# Firefox's Terms of Use for the VM's user, as the owner asked (2026-12-19), so their dialog does not cover the page.
configure_firefox() {
  install -d /etc/firefox/policies
  cat >/etc/firefox/policies/policies.json <<EOF
{
  "policies": {
    "DisableTelemetry": true,
    "DontCheckDefaultBrowser": true,
    "NoDefaultBookmarks": true,
    "OverrideFirstRunPage": "",
    "OverridePostUpdatePage": "",
    "SkipTermsOfUse": true,
    "UserMessaging": { "SkipOnboarding": true, "ExtensionRecommendations": false, "FeatureRecommendations": false }
  }
}
EOF
}

# claudia logs to the standard error only, so the service keeps it in a file. SIGINT is claudia's clean stop: every
# document closes. The unit waits for the built binary, which build.sh makes and then starts the service.
install_service() {
  install -d -o "$user" -g "$user" /var/log/claudia "$home/claudia-data"
  cat >/etc/systemd/system/claudia.service <<EOF
[Unit]
Description=claudia, connected to the other VM's
Wants=network-online.target
After=network-online.target
ConditionPathExists=$home/claudia-src/target/debug/claudia

[Service]
User=$user
ExecStart=$home/claudia-src/target/debug/claudia --data $home/claudia-data --web $home/claudia-src/web/.output/public --port $browser_port --listen $own_address:$device_port --device $other_address:$device_port --author-name $author
KillSignal=SIGINT
TimeoutStopSec=20
# The private address may come up after the service starts, and claudia stops when it cannot listen there.
Restart=on-failure
RestartSec=2
StandardOutput=append:/var/log/claudia/claudia.log
StandardError=append:/var/log/claudia/claudia.log

[Install]
WantedBy=multi-user.target
EOF
  systemctl daemon-reload
  systemctl enable claudia.service
}

add_package_sources
install_packages
install_rustup
configure_desktop
configure_firefox
install_service
