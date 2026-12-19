-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- The sidebar inside an organization: its headers and the pages under each.
-- The instance's default is the settings row 'organization_sidebar' (none:
-- the server's built-in one); an organization with a layout of its own keeps
-- it here, and null means it uses the default.
alter table organizations add column sidebar jsonb null;
