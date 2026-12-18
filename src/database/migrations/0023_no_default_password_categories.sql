-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- The password categories list starts empty: administrators add their own.
-- Removes the ones 0022 started it with. Passwords keep their categories,
-- which are free text.
delete from password_categories
where name in ('Application', 'Cloud', 'Email', 'Network', 'Server', 'Workstation');
