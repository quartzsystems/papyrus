-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Sign-in passwords can be changed and reset. A password someone else set
-- (at creation, by an administrator or on the command line) is temporary:
-- the user must replace it before doing anything else, and it stops working
-- after password_expires_at.
alter table users
    add column password_changed_at timestamptz not null default now(),
    add column password_change_required boolean not null default false,
    add column password_expires_at timestamptz null;
