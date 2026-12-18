-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Password categories: a list kept on the Admin pages that the password form
-- suggests in every organization. A password's category stays free text, so
-- one not on the list is still allowed; renaming one renames it on the
-- passwords that have it. Archived ones are no longer suggested, and names
-- need only be unique among the ones still offered.
create table password_categories (
    id          uuid primary key,
    name        text not null check (length(btrim(name)) between 1 and 50),
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now(),
    archived_at timestamptz null
);
create unique index password_categories_name_key on password_categories (lower(name))
    where archived_at is null;
create trigger password_categories_set_updated_at before update on password_categories
    for each row execute function set_updated_at();

-- Counting and renaming match a password's category without regard to case.
create index passwords_category_idx on passwords (lower(category)) where category <> '';

insert into password_categories (id, name) values
    (gen_random_uuid(), 'Application'),
    (gen_random_uuid(), 'Cloud'),
    (gen_random_uuid(), 'Email'),
    (gen_random_uuid(), 'Network'),
    (gen_random_uuid(), 'Server'),
    (gen_random_uuid(), 'Workstation');
