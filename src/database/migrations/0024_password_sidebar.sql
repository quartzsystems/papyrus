-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- What a password page's sidebar shows: its revisions, its related items and
-- its attachments.

-- Every saved version of a password, the newest being the live one. A revision
-- keeps the sealed value, TOTP secret and notes as they were, byte for byte:
-- they stay sealed with the password's id (see db::passwords), so restoring
-- one copies them back.
create table password_revisions (
    id                  uuid primary key,
    short_id            bigint not null default next_short_id('password_revisions'),
    password_id         uuid not null references passwords (id) on delete cascade,
    created_at          timestamptz not null default clock_timestamp(),
    created_by          uuid null references users (id) on delete set null,
    folder_id           uuid null references password_folders (id) on delete set null,
    name                text not null,
    username            text not null,
    url                 text not null,
    category            text not null,
    access              text not null,
    access_user_ids     uuid[] not null default '{}',
    access_group_ids    uuid[] not null default '{}',
    password_sealed     bytea null,
    strength            smallint null,
    otp_sealed          bytea null,
    notes_sealed        bytea null,
    password_changed_at timestamptz null
);

create unique index password_revisions_short_id_key on password_revisions (short_id);
create index password_revisions_password_idx on password_revisions (password_id, created_at desc);

-- Each existing password starts with one revision: how it is now.
insert into password_revisions (id, password_id, created_at, created_by, folder_id, name,
                                username, url, category, access, access_user_ids,
                                access_group_ids, password_sealed, strength, otp_sealed,
                                notes_sealed, password_changed_at)
select gen_random_uuid(), p.id, p.updated_at, p.created_by, p.folder_id, p.name, p.username,
       p.url, p.category, p.access,
       coalesce((select array_agg(user_id order by user_id) from password_access_users
                 where password_id = p.id), '{}'),
       coalesce((select array_agg(group_id order by group_id) from password_access_groups
                 where password_id = p.id), '{}'),
       p.password_sealed, p.strength, p.otp_sealed, p.notes_sealed, p.password_changed_at
from passwords p;

-- Links between two items of one organization, shown on both. `item_type`
-- names the kind of item; only passwords exist so far. Each pair is stored
-- once, whichever side it was added from.
create table related_items (
    id              uuid primary key,
    organization_id uuid not null references organizations (id) on delete cascade,
    source_type     text not null check (source_type in ('password')),
    source_id       uuid not null,
    target_type     text not null check (target_type in ('password')),
    target_id       uuid not null,
    created_by      uuid null references users (id) on delete set null,
    created_at      timestamptz not null default now(),
    check ((source_type, source_id) <> (target_type, target_id))
);

create unique index related_items_pair_key on related_items (
    least(source_type || ':' || source_id::text, target_type || ':' || target_id::text),
    greatest(source_type || ':' || source_id::text, target_type || ':' || target_id::text)
);
create index related_items_source_idx on related_items (source_type, source_id);
create index related_items_target_idx on related_items (target_type, target_id);

-- A password no longer exists for its links either.
create function delete_password_links() returns trigger
language plpgsql as $$
begin
    delete from related_items
    where (source_type = 'password' and source_id = old.id)
       or (target_type = 'password' and target_id = old.id);
    return old;
end
$$;

create trigger passwords_delete_links after delete on passwords
    for each row execute function delete_password_links();

-- Files attached to an item. The contents live on disk, in the attachments
-- directory under the file's id, sealed in chunks with a key of their own;
-- that key is stored here, wrapped by the organization's data key with the
-- attachment's id as associated data.
create table attachments (
    id              uuid primary key,
    organization_id uuid not null references organizations (id) on delete cascade,
    item_type       text not null check (item_type in ('password')),
    item_id         uuid not null,
    name            text not null check (length(name) between 1 and 255),
    size            bigint not null check (size >= 0),
    content_type    text not null default '',
    wrapped_key     bytea not null,
    created_by      uuid null references users (id) on delete set null,
    created_at      timestamptz not null default now()
);

create index attachments_item_idx on attachments (item_type, item_id, created_at);
