#!/usr/bin/env bash
# Cuts or mends the network between this VM and the other one, as root, with a table of nftables rules of its own
# (Taiga #1133). The browser reaches claudia on 127.0.0.1 and Vagrant on another adapter, so neither is cut.
#
# Usage (vms.sh runs it in each VM): network.sh cut OTHER_ADDRESS | network.sh mend
set -euo pipefail

readonly table=claudia_cut

mend() {
  if nft list table inet "$table" >/dev/null 2>&1; then
    nft delete table inet "$table"
  fi
}

# Drops every packet from and to the other VM; mends first, so that cutting twice leaves one set of rules.
cut() {
  local other_address=$1
  mend
  nft -f - <<EOF
table inet $table {
  chain input {
    type filter hook input priority 0; policy accept;
    ip saddr $other_address drop
  }
  chain output {
    type filter hook output priority 0; policy accept;
    ip daddr $other_address drop
  }
}
EOF
}

case ${1:-} in
  cut) cut "$2" ;;
  mend) mend ;;
  *)
    echo "usage: network.sh cut OTHER_ADDRESS | network.sh mend" >&2
    exit 2
    ;;
esac
