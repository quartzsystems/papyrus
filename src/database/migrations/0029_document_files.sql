-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- A document can be an uploaded file, shown in the page: a PDF or a text
-- file. Its contents live on disk with the attachments', sealed the same way,
-- under the file's own id; its key is stored here, wrapped by the
-- organization's data key with that id as associated data.
alter table documents drop constraint documents_kind_check;
alter table documents
    add constraint documents_kind_check check (kind in ('document', 'canvas', 'file'));

create table document_files (
    id          uuid primary key,
    document_id uuid not null unique references documents (id) on delete cascade,
    file_type   text not null check (file_type in ('pdf', 'text')),
    -- The name it was uploaded with, for downloading it.
    name        text not null check (length(name) between 1 and 255),
    size        bigint not null check (size >= 0),
    wrapped_key bytea not null
);
