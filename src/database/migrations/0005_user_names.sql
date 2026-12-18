-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- A user's name is stored as first and last name. The full name is derived
-- (first and last joined by a space) and never stored, so display_name goes.
-- Existing users get the local part of their e-mail address as first name and
-- an empty last name.

alter table users
    add column first_name text,
    add column last_name  text;

update users
set first_name = split_part(email, '@', 1),
    last_name  = '';

alter table users
    alter column first_name set not null,
    alter column last_name  set not null,
    add constraint users_first_name_check
        check (first_name = btrim(first_name) and length(first_name) > 0),
    add constraint users_last_name_check
        check (last_name = btrim(last_name)),
    drop column display_name;
