// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Select } from "@mantine/core";
import { useState } from "react";
import { ApiProblem } from "../api/problem";
import type { Label, LabelKind } from "./queries";
import { useCreateLabel } from "./queries";

const NEW = "\u0000new:";

interface Props {
  kind: LabelKind;
  label: string;
  labels: readonly Label[];
  value: string | null;
  onChange: (id: string | null) => void;
  /** Whether typing a new name offers to add it. */
  canCreate: boolean;
}

/** Pick an organization type or status, or type a new one to add it. */
export function LabelSelect({ kind, label, labels, value, onChange, canCreate }: Props) {
  const [search, setSearch] = useState("");
  const [error, setError] = useState<string | null>(null);
  const create = useCreateLabel(kind);

  const typed = search.trim();
  const exists = labels.some((l) => l.name.toLowerCase() === typed.toLowerCase());
  const data = labels.map((l) => ({ value: l.id, label: l.name }));
  if (canCreate && typed !== "" && !exists) {
    data.push({ value: `${NEW}${typed}`, label: `+ Add "${typed}"` });
  }

  const change = (next: string | null) => {
    setError(null);
    if (next?.startsWith(NEW) !== true) {
      onChange(next);
      return;
    }
    create.mutate(next.slice(NEW.length), {
      onSuccess: (added) => {
        onChange(added.id);
        setSearch(added.name);
      },
      onError: (e) => {
        setError(
          e instanceof ApiProblem && e.code === "name_taken"
            ? `There is already a ${kind} with that name.`
            : `The ${kind} could not be added. ${e.message}`,
        );
      },
    });
  };

  return (
    <Select
      label={label}
      placeholder={canCreate ? "Choose, or type to add" : "Choose"}
      data={data}
      value={value}
      onChange={change}
      searchable
      clearable
      searchValue={search}
      onSearchChange={setSearch}
      nothingFoundMessage={canCreate ? undefined : `No such ${kind}`}
      error={error}
      disabled={create.isPending}
    />
  );
}
