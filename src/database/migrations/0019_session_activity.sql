-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- When each session was last used: one unused for the instance's idle timeout
-- (`idle_timeout_minutes` in the `security` settings, default 30) ends, on top
-- of the absolute `expires_at`.
alter table sessions add column last_seen_at timestamptz not null default now();
