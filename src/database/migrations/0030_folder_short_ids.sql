-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Short ids for folders, as for passwords and documents, so a folder's
-- address reads ?folder=123456789 rather than its uuid.
alter table password_folders add column short_id bigint;
alter table document_folders add column short_id bigint;
do $$
declare
    r record;
begin
    for r in select id from password_folders order by id loop
        update password_folders set short_id = next_short_id('password_folders') where id = r.id;
    end loop;
    for r in select id from document_folders order by id loop
        update document_folders set short_id = next_short_id('document_folders') where id = r.id;
    end loop;
end
$$;
alter table password_folders
    alter column short_id set not null,
    alter column short_id set default next_short_id('password_folders');
alter table document_folders
    alter column short_id set not null,
    alter column short_id set default next_short_id('document_folders');
create unique index password_folders_short_id_key on password_folders (short_id);
create unique index document_folders_short_id_key on document_folders (short_id);
