# Papyrus

Centralized IT documentation.

Papyrus is a self-hosted documentation platform for managed service providers and
internal IT teams. It keeps everything you need to know about the environments you
support in one place: the organizations you look after, their sites and contacts,
devices and other assets, credentials, and written procedures, all linked to each
other so the answer to "what is this, who owns it and how do I get in" is one search
away.

It runs on your own server as a single service backed by PostgreSQL, and installs from
a native package on Debian, Ubuntu, RHEL, AlmaLinux and Rocky Linux (x86_64).

Papyrus is in early development. Not everything described above is built yet.

## Install

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/install.sh | sudo bash
```

On a fresh install it also sets up PostgreSQL on the same machine and starts Papyrus;
[docs/INSTALL.md](docs/INSTALL.md) explains how to use an existing database instead.

Run the same command again at any time to update to the latest release. Your
configuration and data are kept.

## Uninstall

Remove Papyrus and keep its configuration and data:

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash
```

Remove Papyrus and delete its configuration, encryption key and database. This cannot
be undone:

```sh
curl -fsSL https://github.com/quartzsystems/papyrus/releases/latest/download/uninstall.sh | sudo bash -s -- --delete-data
```

## License

Copyright (C) 2026 Quartz Systems. Papyrus is released under the
[MIT license](LICENSE).
