-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- What a written document says, in Markdown (with HTML, cleaned on save):
-- the published text everyone reads, and one draft being edited, which
-- readers do not see until it is published. Each publish is kept as a
-- numbered revision. Who may see a document works as for passwords.

alter table documents
    add column content text not null default '' check (length(content) <= 1000000),
    add column published_at timestamptz null,
    add column published_by uuid null references users (id) on delete set null,
    add column draft text null check (draft is null or length(draft) <= 1000000),
    add column draft_saved_at timestamptz null,
    add column draft_saved_by uuid null references users (id) on delete set null,
    add column access text not null default 'organization'
        check (access in ('organization', 'specific', 'private'));

create table document_access_users (
    document_id uuid not null references documents (id) on delete cascade,
    user_id     uuid not null references users (id) on delete cascade,
    primary key (document_id, user_id)
);
create index document_access_users_user_idx on document_access_users (user_id);

create table document_access_groups (
    document_id uuid not null references documents (id) on delete cascade,
    group_id    uuid not null references groups (id) on delete cascade,
    primary key (document_id, group_id)
);
create index document_access_groups_group_idx on document_access_groups (group_id);

-- Every published version, numbered from 1.
create table document_revisions (
    id          uuid primary key,
    document_id uuid not null references documents (id) on delete cascade,
    version     integer not null check (version >= 1),
    name        text not null,
    content     text not null,
    created_at  timestamptz not null default clock_timestamp(),
    created_by  uuid null references users (id) on delete set null,
    unique (document_id, version)
);

-- Whether `viewer` may see document `d`: administrators see every one; the
-- rest as its access says. Access to its organization is checked apart.
create function document_visible(d documents, viewer uuid, admin boolean) returns boolean
language sql stable as $$
    select admin or d.access = 'organization' or d.created_by = viewer
        or (d.access = 'specific'
            and (exists (select 1 from document_access_users au
                         where au.document_id = d.id and au.user_id = viewer)
                 or exists (select 1 from document_access_groups ag
                            join group_members gm on gm.group_id = ag.group_id
                            where ag.document_id = d.id and gm.user_id = viewer)))
$$;

-- Passwords shown in a document, in the order they were added. Readers see
-- those they may see, and reveal them as on the password's own page.
create table document_passwords (
    document_id uuid not null references documents (id) on delete cascade,
    password_id uuid not null references passwords (id) on delete cascade,
    created_by  uuid null references users (id) on delete set null,
    created_at  timestamptz not null default clock_timestamp(),
    primary key (document_id, password_id)
);
create index document_passwords_password_idx on document_passwords (password_id);

-- Documents have attachments and related items, as passwords do.
alter table attachments drop constraint attachments_item_type_check;
alter table attachments
    add constraint attachments_item_type_check check (item_type in ('password', 'document'));
alter table related_items drop constraint related_items_source_type_check;
alter table related_items drop constraint related_items_target_type_check;
alter table related_items
    add constraint related_items_source_type_check
        check (source_type in ('password', 'location', 'document')),
    add constraint related_items_target_type_check
        check (target_type in ('password', 'location', 'document'));

create function delete_document_links() returns trigger
language plpgsql as $$
begin
    delete from related_items
    where (source_type = 'document' and source_id = old.id)
       or (target_type = 'document' and target_id = old.id);
    return old;
end
$$;

create trigger documents_delete_links after delete on documents
    for each row execute function delete_document_links();
