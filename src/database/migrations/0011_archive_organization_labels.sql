-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Organization types and statuses can be archived from the Admin pages: an
-- archived one is no longer offered, but organizations that have it keep it.
-- Names need only be unique among the ones still offered, so an archived name
-- can be used again.
alter table organization_types add column archived_at timestamptz null;
alter table organization_statuses add column archived_at timestamptz null;

drop index organization_types_name_key;
create unique index organization_types_name_key on organization_types (lower(name))
    where archived_at is null;
drop index organization_statuses_name_key;
create unique index organization_statuses_name_key on organization_statuses (lower(name))
    where archived_at is null;
