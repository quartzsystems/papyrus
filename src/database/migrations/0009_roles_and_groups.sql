-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Roles, groups and organization access.
--
-- Built-in roles (admin, manager, editor, creator, read_only) live in code; a
-- user with a custom role has role 'custom' and custom_role_id set. The old
-- 'member' role could only read, so its users become read_only.
--
-- Users work in every organization (all_organizations) or in the ones given to
-- them directly and to their groups. Administrators always work in all.

-- A random nine-digit number not yet used in `tbl`'s short_id column.
create function next_short_id(tbl regclass) returns bigint
language plpgsql volatile as $$
declare
    n bigint;
    taken boolean;
begin
    loop
        n := 100000000 + floor(random() * 900000000)::bigint;
        execute format('select exists (select 1 from %s where short_id = $1)', tbl)
            into taken using n;
        exit when not taken;
    end loop;
    return n;
end
$$;

create table roles (
    id          uuid primary key,
    short_id    bigint not null default next_short_id('roles'),
    name        text not null check (length(btrim(name)) between 1 and 100),
    description text not null default '' check (length(description) <= 500),
    permissions text[] not null default '{}',
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now()
);

create unique index roles_short_id_key on roles (short_id);
create unique index roles_name_key on roles (lower(name));

create trigger roles_set_updated_at before update on roles
    for each row execute function set_updated_at();

alter table users drop constraint users_role_check;
update users set role = 'read_only' where role = 'member';
alter table users
    add column custom_role_id uuid null references roles (id),
    add column all_organizations boolean not null default true,
    add constraint users_role_check
        check (role in ('admin', 'manager', 'editor', 'creator', 'read_only', 'custom')),
    add constraint users_custom_role_check
        check ((role = 'custom') = (custom_role_id is not null));

create index users_custom_role_idx on users (custom_role_id) where custom_role_id is not null;

create table user_organizations (
    user_id         uuid not null references users (id) on delete cascade,
    organization_id uuid not null references organizations (id) on delete cascade,
    primary key (user_id, organization_id)
);

create index user_organizations_organization_idx on user_organizations (organization_id);

create table groups (
    id                     uuid primary key,
    short_id               bigint not null default next_short_id('groups'),
    name                   text not null check (length(btrim(name)) between 1 and 100),
    description            text not null default '' check (length(description) <= 500),
    auto_add_organizations boolean not null default false,
    created_at             timestamptz not null default now(),
    updated_at             timestamptz not null default now()
);

create unique index groups_short_id_key on groups (short_id);
create unique index groups_name_key on groups (lower(name));

create trigger groups_set_updated_at before update on groups
    for each row execute function set_updated_at();

create table group_members (
    group_id uuid not null references groups (id) on delete cascade,
    user_id  uuid not null references users (id) on delete cascade,
    primary key (group_id, user_id)
);

create index group_members_user_idx on group_members (user_id);

create table group_organizations (
    group_id        uuid not null references groups (id) on delete cascade,
    organization_id uuid not null references organizations (id) on delete cascade,
    primary key (group_id, organization_id)
);

create index group_organizations_organization_idx on group_organizations (organization_id);
