-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Data keys for secrets that belong to no organization, one per purpose (for
-- example 'auth' for users' TOTP secrets). Each is wrapped by the master key with
-- 'papyrus:instance-key:<purpose>' as associated data, so the table alone opens
-- nothing.
create table instance_keys (
    purpose     text primary key,
    wrapped_key bytea not null,
    created_at  timestamptz not null default now()
);
