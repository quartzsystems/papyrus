// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, FileButton, Group, Input, Text, UnstyledButton } from "@mantine/core";
import { useEffect, useMemo, useState, type DragEvent } from "react";
import { OrganizationAvatar } from "./OrganizationAvatar";
import { LOGO_TYPES, prepareLogo } from "./logo";
import classes from "./LogoInput.module.css";

/** The logo field's value: unchanged, a new image, or none. */
export type LogoChange = { kind: "keep" } | { kind: "set"; image: Blob } | { kind: "remove" };

interface Props {
  name: string;
  /** The logo saved now, if any. */
  currentUrl: string | null;
  value: LogoChange;
  onChange: (value: LogoChange) => void;
}

/** Drop or browse for an image; it is made small before it is sent. */
export function LogoInput({ name, currentUrl, value, onChange }: Props) {
  const [over, setOver] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const image = value.kind === "set" ? value.image : null;
  const preview = useMemo(() => (image === null ? null : URL.createObjectURL(image)), [image]);
  useEffect(
    () => () => {
      if (preview !== null) URL.revokeObjectURL(preview);
    },
    [preview],
  );

  const shown = value.kind === "set" ? preview : value.kind === "remove" ? null : currentUrl;

  const take = (file: File | null) => {
    if (file === null) return;
    setError(null);
    prepareLogo(file).then(
      (prepared) => {
        onChange({ kind: "set", image: prepared });
      },
      (e: unknown) => {
        setError(e instanceof Error ? e.message : "The image could not be read.");
      },
    );
  };

  const drop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setOver(false);
    take(event.dataTransfer.files.item(0));
  };

  return (
    <Input.Wrapper label="Logo" error={error}>
      <div
        className={classes.zone}
        data-over={over ? true : undefined}
        onDragOver={(e) => {
          e.preventDefault();
          setOver(true);
        }}
        onDragLeave={() => {
          setOver(false);
        }}
        onDrop={drop}
      >
        {shown !== null ? (
          <Group gap="md">
            <OrganizationAvatar name={name} logoUrl={shown} size="4rem" />
            <Group gap="xs">
              <FileButton onChange={take} accept={LOGO_TYPES.join(",")}>
                {(props) => (
                  <Button variant="default" size="xs" {...props}>
                    Replace
                  </Button>
                )}
              </FileButton>
              <Button
                variant="subtle"
                color="red"
                size="xs"
                onClick={() => {
                  onChange(currentUrl === null ? { kind: "keep" } : { kind: "remove" });
                }}
              >
                Remove
              </Button>
            </Group>
          </Group>
        ) : (
          <>
            <Text size="sm">
              <FileButton onChange={take} accept={LOGO_TYPES.join(",")}>
                {(props) => (
                  <UnstyledButton className={classes.browse} {...props}>
                    Browse
                  </UnstyledButton>
                )}
              </FileButton>{" "}
              or drop an image here
            </Text>
            <Text size="xs" c="dimmed">
              PNG, JPEG, WebP, GIF or SVG, up to 10 MB. It is shrunk to fit 256 × 256 pixels.
            </Text>
          </>
        )}
      </div>
    </Input.Wrapper>
  );
}
