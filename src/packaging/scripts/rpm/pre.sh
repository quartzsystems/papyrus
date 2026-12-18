# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

# RPM %pre. Creates the papyrus system user before files are installed.

if ! getent group papyrus >/dev/null 2>&1; then
  groupadd --system papyrus
fi
if ! getent passwd papyrus >/dev/null 2>&1; then
  useradd --system --gid papyrus --home-dir /var/lib/papyrus --no-create-home \
    --shell /usr/sbin/nologin --comment "Papyrus documentation platform" papyrus
fi
