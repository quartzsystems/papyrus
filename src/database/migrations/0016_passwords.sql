-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Passwords stored for an organization, in optional folders.
--
-- Each organization has its own data key, wrapped by the `organizations`
-- instance key with the organization id as associated data. A password's value
-- and its TOTP secret are sealed with that key, the password's id as
-- associated data; neither is ever stored or logged in the clear.

create table organization_keys (
    organization_id uuid primary key references organizations (id) on delete cascade,
    wrapped_key     bytea not null,
    created_at      timestamptz not null default now()
);

create table password_folders (
    id              uuid primary key,
    organization_id uuid not null references organizations (id) on delete cascade,
    name            text not null check (length(btrim(name)) between 1 and 100),
    created_at      timestamptz not null default now(),
    updated_at      timestamptz not null default now()
);

create unique index password_folders_name_key on password_folders (organization_id, lower(name));

create trigger password_folders_set_updated_at before update on password_folders
    for each row execute function set_updated_at();

create table passwords (
    id                  uuid primary key,
    short_id            bigint not null default next_short_id('passwords'),
    organization_id     uuid not null references organizations (id) on delete cascade,
    folder_id           uuid null references password_folders (id) on delete set null,
    name                text not null check (length(btrim(name)) between 1 and 200),
    username            text not null default '',
    url                 text not null default '',
    kind                text not null default 'general' check (kind in ('general')),
    category            text not null default '',
    notes               text not null default '',
    password_sealed     bytea null,
    -- Strength of the password when saved, 0 (very weak) to 4 (very strong).
    strength            smallint null check (strength between 0 and 4),
    otp_sealed          bytea null,
    password_changed_at timestamptz null,
    created_at          timestamptz not null default now(),
    updated_at          timestamptz not null default now(),
    archived_at         timestamptz null,
    check ((password_sealed is null) = (strength is null))
);

create unique index passwords_short_id_key on passwords (short_id);
create index passwords_organization_idx on passwords (organization_id);
create index passwords_folder_idx on passwords (folder_id) where folder_id is not null;

create trigger passwords_set_updated_at before update on passwords
    for each row execute function set_updated_at();
