-- Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
-- licensed under the terms of the MIT license which can be found in the
-- root directory of this project.

-- Drops the plaintext `notes` column; notes live only in `notes_sealed` (0020).
-- `papyrus serve` before this migration sealed any notes still here and emptied
-- the column. A database that still holds notes text never ran that step, so
-- this refuses rather than lose them.
do $$
begin
    if exists (select from passwords where notes <> '') then
        raise exception using
            message = 'passwords.notes still holds plaintext notes that were never sealed; nothing was changed',
            hint = 'Start the previous Papyrus version once (papyrus serve seals them at startup), then migrate again.';
    end if;
end
$$;

alter table passwords drop column notes;
