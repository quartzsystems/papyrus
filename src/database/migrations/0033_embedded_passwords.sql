-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- A password embedded in a document is made there and belongs to it: its
-- kind is 'embedded', it names its document, and it is in no folder. It is
-- listed with the organization's other passwords and related to its
-- document. Documents no longer link to general passwords: each link made so
-- far becomes a related item, so nothing shown together is lost.
alter table passwords drop constraint passwords_kind_check;
alter table passwords
    add column document_id uuid null references documents (id) on delete cascade,
    add constraint passwords_kind_check check (kind in ('general', 'embedded')),
    add constraint passwords_embedded_check
        check ((kind = 'embedded') = (document_id is not null)),
    add constraint passwords_embedded_folder_check
        check (document_id is null or folder_id is null);
create index passwords_document_idx on passwords (document_id) where document_id is not null;

insert into related_items (id, organization_id, source_type, source_id, target_type,
                           target_id, created_by, created_at)
select gen_random_uuid(), d.organization_id, 'document', dp.document_id, 'password',
       dp.password_id, dp.created_by, dp.created_at
from document_passwords dp
join documents d on d.id = dp.document_id
on conflict do nothing;

drop table document_passwords;
