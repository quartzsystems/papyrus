-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Append-only audit trail, written in the same transaction as the change it
-- records. `at` is the event time; rows are never updated, so there is no
-- updated_at. organization_id is null for instance-level events such as login.
create table audit_log (
    id              uuid primary key,
    at              timestamptz not null default now(),
    actor_id        uuid null references users (id),
    organization_id uuid null references organizations (id),
    action          text not null,
    resource_type   text not null,
    resource_id     uuid null,
    ip              inet null,
    detail          jsonb not null default '{}'::jsonb
);

create index audit_log_organization_id_idx on audit_log (organization_id, at);
create index audit_log_actor_id_idx on audit_log (actor_id, at);
create index audit_log_resource_idx on audit_log (resource_type, resource_id);
create index audit_log_at_idx on audit_log (at);

create function audit_log_append_only() returns trigger
language plpgsql as $$
begin
    raise exception 'audit_log is append-only';
end;
$$;

create trigger audit_log_no_update before update or delete on audit_log
    for each statement execute function audit_log_append_only();

create trigger audit_log_no_truncate before truncate on audit_log
    for each statement execute function audit_log_append_only();
