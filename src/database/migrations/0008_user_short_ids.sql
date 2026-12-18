-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- A short number for each user, for addresses such as
-- /admin/users/789237983/edit; the API keeps using the UUID.
--
-- Nine digits, never starting with 0, drawn at random: it says nothing about
-- how many users there are or in which order they were added.

create function next_user_short_id() returns bigint
language plpgsql volatile as $$
declare
    n bigint;
begin
    loop
        n := 100000000 + floor(random() * 900000000)::bigint;
        exit when not exists (select 1 from users where short_id = n);
    end loop;
    return n;
end
$$;

alter table users add column short_id bigint;

-- One statement per user, so each draw sees the numbers given out before it.
do $$
declare
    r record;
begin
    for r in select id from users loop
        update users set short_id = next_user_short_id() where id = r.id;
    end loop;
end
$$;

alter table users
    alter column short_id set not null,
    alter column short_id set default next_user_short_id();
create unique index users_short_id_key on users (short_id);
