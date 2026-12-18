-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- An administrator can require two-factor authentication of one user, whatever
-- the instance setting says. Whether MFA is on is still derived from user_totp.
alter table users add column mfa_required boolean not null default false;
