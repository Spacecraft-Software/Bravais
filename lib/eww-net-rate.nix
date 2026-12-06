# SPDX-License-Identifier: GPL-3.0-or-later
# Steelbore Bravais — the network-rate expression both eww bars show
# (users/mj/eww.nix for Niri and Margo, modules/desktops/leftwm.nix), kept
# here so the two cannot drift apart (constraint #26).
#
# eww's built-in EWW_NET refreshes every 2 s with one entry per interface,
# {"NET_UP": …, "NET_DOWN": …}, in bytes per second. Only physical links
# count (en*, eth*, wl*): loopback carries no traffic worth showing, and a
# tunnel (AdGuard's tun, WireGuard) re-carries what the physical link already
# counted, so adding it would double the figure. The result is one short
# string — "0B", "512K", "2.3M" — so the label stays narrow; no extra process,
# since eww evaluates jq() in-process.
#
# Takes the field name, "NET_DOWN" or "NET_UP", and returns a yuck
# expression for a `:text`. The 'r' flag makes jq() return the raw string,
# not its JSON (quoted) form; eww's jaq 1.5 floors to a float, hence the
# rtrimstr(".0") that turns "73.0" into "73".
field:
"jq(EWW_NET, '[to_entries[] | select(.key | test(\"^(en|eth|wl)\")) | .value.${field}] | add // 0 | if . >= 1048576 then [((. / 104857.6 | floor) / 10), \"M\"] elif . >= 1024 then [(. / 1024 | floor), \"K\"] else [floor, \"B\"] end | (.[0] | tostring | rtrimstr(\".0\")) + .[1]', 'r')"
