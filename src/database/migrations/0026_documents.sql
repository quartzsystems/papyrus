-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Documents of an organization, in optional folders. Only what the list shows
-- so far: a name, who made it, and who last changed it and when. Moving one
-- between folders or archiving it is not a change to it.

create table document_folders (
    id              uuid primary key,
    organization_id uuid not null references organizations (id) on delete cascade,
    name            text not null check (length(btrim(name)) between 1 and 100),
    created_at      timestamptz not null default now(),
    updated_at      timestamptz not null default now()
);

create unique index document_folders_name_key on document_folders (organization_id, lower(name));

create trigger document_folders_set_updated_at before update on document_folders
    for each row execute function set_updated_at();

create table documents (
    id              uuid primary key,
    short_id        bigint not null default next_short_id('documents'),
    organization_id uuid not null references organizations (id) on delete cascade,
    folder_id       uuid null references document_folders (id) on delete set null,
    name            text not null check (length(btrim(name)) between 1 and 200),
    -- Its owner: who made it.
    created_by      uuid null references users (id) on delete set null,
    created_at      timestamptz not null default now(),
    -- The last change, null until there is one.
    updated_at      timestamptz null,
    updated_by      uuid null references users (id) on delete set null,
    archived_at     timestamptz null
);

create unique index documents_short_id_key on documents (short_id);
create index documents_organization_idx on documents (organization_id);
create index documents_folder_idx on documents (folder_id) where folder_id is not null;
