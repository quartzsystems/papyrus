-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Instance settings, one JSON document per key. A missing row means the
-- defaults the server knows. Keys: 'security' (MFA requirement, password policy).
create table settings (
    key        text primary key,
    value      jsonb not null,
    updated_at timestamptz not null default now()
);

create trigger settings_set_updated_at before update on settings
    for each row execute function set_updated_at();
