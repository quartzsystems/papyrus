-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Organization types and statuses: short lists every organization picks from.
-- A few common ones to start with; anyone who can create organizations adds
-- more.
create table organization_types (
    id         uuid primary key,
    name       text not null check (length(btrim(name)) between 1 and 50),
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);
create unique index organization_types_name_key on organization_types (lower(name));
create trigger organization_types_set_updated_at before update on organization_types
    for each row execute function set_updated_at();

create table organization_statuses (
    id         uuid primary key,
    name       text not null check (length(btrim(name)) between 1 and 50),
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now()
);
create unique index organization_statuses_name_key on organization_statuses (lower(name));
create trigger organization_statuses_set_updated_at before update on organization_statuses
    for each row execute function set_updated_at();

insert into organization_types (id, name) values
    (gen_random_uuid(), 'Client'),
    (gen_random_uuid(), 'Prospect'),
    (gen_random_uuid(), 'Vendor'),
    (gen_random_uuid(), 'Partner'),
    (gen_random_uuid(), 'Internal');
insert into organization_statuses (id, name) values
    (gen_random_uuid(), 'Active'),
    (gen_random_uuid(), 'Inactive');

-- Short ids, as for users, roles and groups, for addresses such as
-- /organizations/123456789.
alter table organizations add column short_id bigint;
do $$
declare
    r record;
begin
    for r in select id from organizations order by id loop
        update organizations set short_id = next_short_id('organizations') where id = r.id;
    end loop;
end
$$;
alter table organizations
    alter column short_id set not null,
    alter column short_id set default next_short_id('organizations');
create unique index organizations_short_id_key on organizations (short_id);

alter table organizations
    add column type_id uuid null references organization_types (id) on delete set null,
    add column status_id uuid null references organization_statuses (id) on delete set null,
    add column description text not null default '' check (length(description) <= 2000);
create index organizations_type_id_idx on organizations (type_id);
create index organizations_status_id_idx on organizations (status_id);

-- An organization's logo: at most one, kept out of organizations so that
-- reading an organization never reads the image. Same rules as profile
-- pictures: raster formats only, never SVG.
create table organization_logos (
    organization_id uuid primary key references organizations (id) on delete cascade,
    content_type    text not null
        check (content_type in ('image/png', 'image/jpeg', 'image/webp')),
    data            bytea not null check (octet_length(data) between 1 and 524288),
    updated_at      timestamptz not null default now()
);

-- An organization's sites. One of them is the primary location.
create table organization_locations (
    id              uuid primary key,
    organization_id uuid not null references organizations (id) on delete cascade,
    name            text not null check (length(btrim(name)) between 1 and 100),
    address_1       text not null check (length(btrim(address_1)) between 1 and 200),
    address_2       text not null default '' check (length(address_2) <= 200),
    city            text not null default '' check (length(city) <= 100),
    region          text not null default '' check (length(region) <= 100),
    postal_code     text not null default '' check (length(postal_code) <= 20),
    country         text null check (country ~ '^[A-Z]{2}$'),
    is_primary      boolean not null default false,
    created_at      timestamptz not null default now(),
    updated_at      timestamptz not null default now(),
    archived_at     timestamptz null
);
create index organization_locations_organization_id_idx on organization_locations (organization_id);
create unique index organization_locations_primary_key on organization_locations (organization_id)
    where is_primary and archived_at is null;
create trigger organization_locations_set_updated_at before update on organization_locations
    for each row execute function set_updated_at();

-- Each user's favorite organizations, and the ones they opened last.
create table organization_favorites (
    user_id         uuid not null references users (id) on delete cascade,
    organization_id uuid not null references organizations (id) on delete cascade,
    created_at      timestamptz not null default now(),
    primary key (user_id, organization_id)
);
create index organization_favorites_organization_id_idx on organization_favorites (organization_id);

create table organization_visits (
    user_id         uuid not null references users (id) on delete cascade,
    organization_id uuid not null references organizations (id) on delete cascade,
    visited_at      timestamptz not null default now(),
    primary key (user_id, organization_id)
);
create index organization_visits_recent_idx on organization_visits (user_id, visited_at desc);
create index organization_visits_organization_id_idx on organization_visits (organization_id);
