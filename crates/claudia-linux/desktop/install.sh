#!/bin/sh
# Puts composes among the programs of this person's GNOME desktop, until claudia has a package (Taiga #1259). It starts the
# program built in this checkout, so the checkout has to stay where it is.
#
#   crates/claudia-linux/desktop/install.sh            the release build
#   crates/claudia-linux/desktop/install.sh debug      the debug build
#   crates/claudia-linux/desktop/install.sh remove     takes composes away again; no document is touched
#
#   crates/claudia-linux/desktop/install.sh profile [debug]     prints the AppArmor profile that Ubuntu 24.04 needs
set -eu

here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
id=de.claudiaoffice.composes
entry=$data/applications/$id.desktop
icon=$data/icons/hicolor/scalable/apps/$id.svg
target=$(cd "$here/../../.." && pwd)/target

if [ "${1:-release}" = profile ]; then
    sed "s|/usr/bin/claudia-linux|$target/${2:-release}/claudia-linux|" "$here/apparmor"
    exit 0
fi

if [ "${1:-release}" = remove ]; then
    rm -f "$entry" "$icon"
    echo "Claudia Composes is no longer among the programs."
    exit 0
fi

program=$target/${1:-release}/claudia-linux
if [ ! -x "$program" ]; then
    echo "There is no $program yet. Build it first: cargo build --release --bin claudia-linux" >&2
    exit 1
fi

mkdir -p "$(dirname "$entry")" "$(dirname "$icon")"
cp "$here/$id.svg" "$icon"
# In quotes, as the path can have spaces.
sed "s|^Exec=claudia-linux|Exec=\"$program\"|" "$here/$id.desktop" > "$entry"
echo "Claudia Composes is among the programs now.."

# Without a profile for WebKit's sandbox, claudia would end as soon as it shows a page. Only an administrator can add one.
restricted=$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null || echo 0)
if [ "$restricted" = 1 ] && [ ! -e /etc/apparmor.d/bwrap-userns-restrict ] && [ ! -e /etc/apparmor.d/claudia-linux ]; then
    echo "This system needs a profile before claudia can show a page. Add it once, with your password:"
    echo "  '$here/install.sh' profile ${1:-release} | sudo tee /etc/apparmor.d/claudia-linux"
    echo "  sudo apparmor_parser --replace /etc/apparmor.d/claudia-linux"
fi
