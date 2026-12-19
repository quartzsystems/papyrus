// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Text, TextInput, Title, Tooltip, UnstyledButton } from "@mantine/core";
import { useState } from "react";
import { useRenameDocument, type DocumentView } from "../documents/queries";

/** A canvas's name, top left; clicking it renames the canvas, for those who may. */
export function CanvasTitle({
  canvas,
  editable,
}: {
  canvas: DocumentView;
  editable: boolean;
}) {
  const rename = useRenameDocument();
  const [draft, setDraft] = useState<string | null>(null);

  if (!editable) return <Title order={1}>{canvas.name}</Title>;

  if (draft === null) {
    return (
      <Tooltip label="Rename" openDelay={600} position="bottom-start">
        <UnstyledButton
          aria-label={`Rename ${canvas.name}`}
          onClick={() => {
            rename.reset();
            setDraft(canvas.name);
          }}
        >
          <Title order={1}>{canvas.name}</Title>
        </UnstyledButton>
      </Tooltip>
    );
  }

  const save = () => {
    const name = draft.trim();
    if (name === "" || name === canvas.name) {
      setDraft(null);
      return;
    }
    rename.mutate(
      { id: canvas.id, name },
      {
        onSuccess: () => {
          setDraft(null);
        },
      },
    );
  };
  return (
    <div>
      <TextInput
        aria-label="Name"
        size="lg"
        maxLength={200}
        autoFocus
        value={draft}
        disabled={rename.isPending}
        onChange={(e) => {
          setDraft(e.currentTarget.value);
        }}
        onFocus={(e) => {
          e.currentTarget.select();
        }}
        onBlur={save}
        onKeyDown={(e) => {
          if (e.key === "Enter") save();
          if (e.key === "Escape") setDraft(null);
        }}
      />
      {rename.isError && (
        <Text size="sm" c="red" mt={4}>
          The name could not be saved. {rename.error.message}
        </Text>
      )}
    </div>
  );
}
