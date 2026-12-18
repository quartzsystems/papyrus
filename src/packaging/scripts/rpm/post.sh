# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# RPM %post: $1 is 1 on first install, 2 or more on upgrade.

if [ "$1" -eq 1 ]; then
  /usr/lib/papyrus/package-hooks.sh install
else
  /usr/lib/papyrus/package-hooks.sh upgrade
fi
