-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- For managing users: when each one last signed in, and deleting users.
--
-- A deleted user is archived, not removed, so the audit log keeps naming who
-- did what. Its e-mail address is free again: only active users must have
-- distinct addresses.

alter table users add column last_login_at timestamptz null;

update users u
set last_login_at = (
    select max(a.at) from audit_log a
    where a.actor_id = u.id and a.action = 'auth.login'
);

drop index users_email_key;
create unique index users_email_key on users (email) where archived_at is null;
