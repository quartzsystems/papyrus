-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Related items take an organization's locations as well as its passwords.
alter table related_items drop constraint related_items_source_type_check;
alter table related_items drop constraint related_items_target_type_check;
alter table related_items
    add constraint related_items_source_type_check check (source_type in ('password', 'location')),
    add constraint related_items_target_type_check check (target_type in ('password', 'location'));

create function delete_location_links() returns trigger
language plpgsql as $$
begin
    delete from related_items
    where (source_type = 'location' and source_id = old.id)
       or (target_type = 'location' and target_id = old.id);
    return old;
end
$$;

create trigger organization_locations_delete_links after delete on organization_locations
    for each row execute function delete_location_links();
