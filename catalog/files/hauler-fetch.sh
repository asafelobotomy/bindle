#!/bin/sh
# Managed by Bindle
# pacman's XferCommand and makepkg's DLAGENTS: `hauler-fetch <tool> <curl options...>`.
# hauler downloads while it is installed, and curl does the moment it isn't, so taking hauler
# off never leaves pacman unable to download anything (not even hauler again).
from=$1
shift
if [ -x /usr/bin/hauler ]; then
    exec /usr/bin/hauler curl --hauler-from "$from" "$@"
fi
exec /usr/bin/curl "$@"
