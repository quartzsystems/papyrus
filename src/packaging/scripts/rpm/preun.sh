# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# RPM %preun: $1 is 0 on removal (stop and disable), 1 or more on upgrade.

if [ "$1" -eq 0 ]; then
  /usr/lib/papyrus/package-hooks.sh remove
fi
