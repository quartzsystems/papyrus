-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- An organization's home page: its Quick Notes, and what its users open.

-- What everyone working for the organization should know first, in Markdown.
alter table organizations
    add column quick_notes text not null default '' check (length(quick_notes) <= 20000);

-- When each user last opened each password or document, and how often:
-- Recently Viewed, Popular Passwords and Not Viewed. Opening one again within
-- half an hour moves it up the user's recent ones without counting twice.
-- `item_id` names a password or a document, as `item_type` says; an item
-- that is gone leaves rows no query joins to.
create table item_views (
    user_id         uuid not null references users (id) on delete cascade,
    item_type       text not null check (item_type in ('password', 'document')),
    item_id         uuid not null,
    organization_id uuid not null references organizations (id) on delete cascade,
    views           integer not null default 1 check (views >= 1),
    viewed_at       timestamptz not null default now(),
    primary key (user_id, item_type, item_id)
);
create index item_views_item_idx on item_views (organization_id, item_type, item_id);
create index item_views_recent_idx on item_views (user_id, organization_id, viewed_at desc);
