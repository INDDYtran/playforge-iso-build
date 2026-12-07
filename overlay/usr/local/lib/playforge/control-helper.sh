#!/bin/sh
# Kompatibilität für Installationen, deren systemd-Units noch diesen Pfad
# aufrufen (playforge-autoupdate.service, playforge-cpu-tune.service wurden
# früher so erzeugt). Die Logik liegt in /usr/local/bin/playforge-helper.
exec /usr/local/bin/playforge-helper "$@"
