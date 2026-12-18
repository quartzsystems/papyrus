-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Keeps updated_at current on every UPDATE; shared by all tables.
create function set_updated_at() returns trigger
language plpgsql as $$
begin
    new.updated_at := now();
    return new;
end;
$$;

-- Instance-wide user accounts. Users are not tenant-owned: one user may later be
-- granted access to many organizations through access groups.
create table users (
    id            uuid primary key,
    email         text not null check (email = lower(btrim(email)) and email like '%_@_%'),
    display_name  text not null check (length(btrim(display_name)) > 0),
    password_hash text not null,
    role          text not null check (role in ('admin', 'member')),
    created_at    timestamptz not null default now(),
    updated_at    timestamptz not null default now(),
    archived_at   timestamptz null
);

create unique index users_email_key on users (email);

create trigger users_set_updated_at before update on users
    for each row execute function set_updated_at();
