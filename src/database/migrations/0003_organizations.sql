-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Client organizations: the tenants. Every tenant-owned table references this
-- table through `organization_id uuid not null` with an index.
create table organizations (
    id          uuid primary key,
    name        text not null check (length(btrim(name)) between 1 and 200),
    short_name  text null check (short_name is null or length(btrim(short_name)) between 1 and 32),
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now(),
    archived_at timestamptz null
);

create index organizations_name_idx on organizations (lower(name));

create trigger organizations_set_updated_at before update on organizations
    for each row execute function set_updated_at();
