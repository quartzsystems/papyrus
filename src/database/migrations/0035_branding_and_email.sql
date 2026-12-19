-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- The instance's own logo, shown in place of the Papyrus one: at most one
-- row. Same rules as organization logos: raster formats only, never SVG.
-- The 'branding' (accent colour, corners, site URL) and 'email' (SMTP
-- server) settings are kept in settings, as JSON.
create table instance_logo (
    singleton    boolean primary key default true check (singleton),
    content_type text not null
        check (content_type in ('image/png', 'image/jpeg', 'image/webp')),
    data         bytea not null check (octet_length(data) between 1 and 524288),
    updated_at   timestamptz not null default now()
);
