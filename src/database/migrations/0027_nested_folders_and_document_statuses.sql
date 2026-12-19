-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Folders inside folders, for passwords and documents alike. A folder's
-- parent is in the same organization and never the folder itself or one
-- inside it; the application checks both. Names are unique among a folder's
-- siblings rather than in the whole organization. Deleting a folder moves
-- what it holds up one level, which the application does first; the foreign
-- key only keeps a row from pointing at a folder that is gone.
alter table password_folders
    add column parent_id uuid null references password_folders (id) on delete set null,
    add check (parent_id <> id);
drop index password_folders_name_key;
create unique index password_folders_name_key on password_folders
    (organization_id, coalesce(parent_id, '00000000-0000-0000-0000-000000000000'), lower(name));
create index password_folders_parent_idx on password_folders (parent_id) where parent_id is not null;

alter table document_folders
    add column parent_id uuid null references document_folders (id) on delete set null,
    add check (parent_id <> id);
drop index document_folders_name_key;
create unique index document_folders_name_key on document_folders
    (organization_id, coalesce(parent_id, '00000000-0000-0000-0000-000000000000'), lower(name));
create index document_folders_parent_idx on document_folders (parent_id) where parent_id is not null;

-- Document statuses: a list kept on the Admin pages, each shown as a dot of
-- its color (a name from the web UI's palette) beside the documents that
-- have it. Archived ones are no longer offered; documents keep them. Names
-- need only be unique among the ones still offered.
create table document_statuses (
    id          uuid primary key,
    name        text not null check (length(btrim(name)) between 1 and 50),
    color       text not null,
    created_at  timestamptz not null default now(),
    updated_at  timestamptz not null default now(),
    archived_at timestamptz null
);
create unique index document_statuses_name_key on document_statuses (lower(name))
    where archived_at is null;
create trigger document_statuses_set_updated_at before update on document_statuses
    for each row execute function set_updated_at();

insert into document_statuses (id, name, color) values
    (gen_random_uuid(), 'Draft', 'gray'),
    (gen_random_uuid(), 'Unverified', 'yellow'),
    (gen_random_uuid(), 'Needs Revision', 'orange'),
    (gen_random_uuid(), 'Complete', 'green');

alter table documents
    add column status_id uuid null references document_statuses (id) on delete set null;
create index documents_status_idx on documents (status_id) where status_id is not null;
