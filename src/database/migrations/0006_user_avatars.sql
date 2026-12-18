-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- A user's profile picture: at most one, kept in the database with everything
-- else so a database backup is complete. A user without a row gets the default
-- picture. Kept out of users so that reading a user never reads the image.
-- Only raster formats a browser shows in an <img>; never SVG, which can carry
-- script.

create table user_avatars (
    user_id      uuid primary key references users (id) on delete cascade,
    content_type text not null
        check (content_type in ('image/png', 'image/jpeg', 'image/webp')),
    data         bytea not null check (octet_length(data) between 1 and 524288),
    updated_at   timestamptz not null default now()
);
