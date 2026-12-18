-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Server-side browser sessions. Only the SHA-256 of the session token is stored,
-- so a database leak does not leak usable session cookies. Rows are deleted on
-- logout and expiry; they are not domain data.
create table sessions (
    id          uuid primary key,
    token_hash  bytea not null,
    user_id     uuid not null references users (id),
    csrf_token  text not null,
    ip          inet null,
    user_agent  text null,
    expires_at  timestamptz not null,
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now()
);

create unique index sessions_token_hash_key on sessions (token_hash);
create index sessions_user_id_idx on sessions (user_id);
create index sessions_expires_at_idx on sessions (expires_at);

create trigger sessions_set_updated_at before update on sessions
    for each row execute function set_updated_at();
