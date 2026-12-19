-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Links e-mailed to reset a forgotten password. Only the SHA-256 of the token
-- is kept; the token itself is only in the e-mail. A link works once, until
-- it expires, and only the newest of a user's links works.
create table password_resets (
    id          uuid primary key,
    user_id     uuid not null references users (id) on delete cascade,
    token_hash  bytea not null unique check (octet_length(token_hash) = 32),
    -- Who sent it: the user themself (null), or an administrator.
    sent_by     uuid references users (id) on delete set null,
    created_at  timestamptz not null default now(),
    expires_at  timestamptz not null
);

create index password_resets_user_id_idx on password_resets (user_id);
