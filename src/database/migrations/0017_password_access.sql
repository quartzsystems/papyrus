-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Who may see a stored password, on top of access to its organization:
--   organization  everyone with access to the organization (the default);
--   specific      the users and groups listed below;
--   private       only the user who created it.
-- Administrators and the creator always see their organizations' passwords.
alter table passwords
    add column access text not null default 'organization'
        check (access in ('organization', 'specific', 'private')),
    add column created_by uuid null references users (id) on delete set null;

create table password_access_users (
    password_id uuid not null references passwords (id) on delete cascade,
    user_id     uuid not null references users (id) on delete cascade,
    primary key (password_id, user_id)
);

create index password_access_users_user_idx on password_access_users (user_id);

create table password_access_groups (
    password_id uuid not null references passwords (id) on delete cascade,
    group_id    uuid not null references groups (id) on delete cascade,
    primary key (password_id, group_id)
);

create index password_access_groups_group_idx on password_access_groups (group_id);
