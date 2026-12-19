// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  ColorSwatch,
  Group,
  Popover,
  Tooltip,
  UnstyledButton,
  VisuallyHidden,
} from "@mantine/core";
import {
  IconAlignCenter,
  IconAlignLeft,
  IconAlignRight,
  IconBorderStyle2,
  IconEyeOff,
  IconLine,
  IconLineDashed,
  IconLineDotted,
  IconPalette,
  IconPencil,
  IconTrash,
  IconTriangleSquareCircle,
  type Icon,
} from "@tabler/icons-react";
import { useState, type ReactNode } from "react";
import {
  colorOf,
  COLORS,
  DEFAULT_SHAPE,
  SHAPES,
  shapeDetail,
  shapePath,
  type CanvasNode,
  type NodeAlign,
  type NodeOutline,
} from "./nodes";
import classes from "./CanvasNodes.module.css";

/** What the toolbar changes on every selected node. */
export type NodePatch = Partial<Pick<CanvasNode, "color" | "align" | "shape" | "outline">>;

const ALIGNS: readonly { align: NodeAlign; label: string; icon: Icon }[] = [
  { align: "left", label: "Align left", icon: IconAlignLeft },
  { align: "center", label: "Align center", icon: IconAlignCenter },
  { align: "right", label: "Align right", icon: IconAlignRight },
];

const OUTLINES: readonly { outline: NodeOutline; label: string; icon: Icon }[] = [
  { outline: "solid", label: "Solid outline", icon: IconLine },
  { outline: "dashed", label: "Dashed outline", icon: IconLineDashed },
  { outline: "dotted", label: "Dotted outline", icon: IconLineDotted },
  { outline: "none", label: "No outline", icon: IconEyeOff },
];

const COLOR_NAMES: Record<(typeof COLORS)[number], string> = {
  red: "Red",
  orange: "Orange",
  yellow: "Yellow",
  green: "Green",
  cyan: "Cyan",
  purple: "Purple",
};

const icon = (I: Icon) => <I aria-hidden size="1.125rem" stroke={1.5} />;

/**
 * Above the selection: Delete, Color, Edit, Text Align, Shape and Outline,
 * as far as they apply to what is selected.
 */
export function NodeToolbar({
  nodes,
  left,
  top,
  onDelete,
  onEdit,
  onPatch,
}: {
  nodes: readonly CanvasNode[];
  /** Where its bottom middle goes, in pixels on the surface. */
  left: number;
  top: number;
  onDelete: () => void;
  /** Starts typing the text of the one node selected; absent when there is none to type. */
  onEdit?: () => void;
  onPatch: (patch: NodePatch) => void;
}) {
  const cards = nodes.every((n) => n.kind === "card");
  const first = nodes[0];
  const same = <K extends keyof CanvasNode>(k: K) =>
    nodes.every((n) => n[k] === first?.[k]) ? first?.[k] : undefined;
  return (
    <Group
      gap={2}
      wrap="nowrap"
      className={classes.toolbar}
      style={{ left, top }}
      role="toolbar"
      aria-label="Selection"
      onPointerDown={(e) => {
        e.stopPropagation();
      }}
    >
      <Tool label="Delete" onClick={onDelete}>
        {icon(IconTrash)}
      </Tool>
      <Picker label="Color" icon={IconPalette}>
        {(close) => (
          <Group gap={6} wrap="nowrap" p={4}>
            {[undefined, ...COLORS].map((c) => (
              <UnstyledButton
                key={c ?? "default"}
                aria-label={c === undefined ? "Default color" : COLOR_NAMES[c]}
                aria-pressed={same("color") === c}
                onClick={() => {
                  onPatch({ color: c });
                  close();
                }}
              >
                <ColorSwatch
                  color={colorOf(c)}
                  size="1.5rem"
                  withShadow={false}
                  style={{
                    outline:
                      same("color") === c
                        ? "calc(0.125rem * var(--mantine-scale)) solid var(--mantine-color-text)"
                        : undefined,
                    outlineOffset: "calc(0.125rem * var(--mantine-scale))",
                  }}
                />
              </UnstyledButton>
            ))}
            <label>
              <VisuallyHidden>Custom color</VisuallyHidden>
              <input
                type="color"
                aria-label="Custom color"
                value={same("color")?.startsWith("#") ? (same("color") ?? undefined) : undefined}
                style={{
                  width: "1.5rem",
                  height: "1.5rem",
                  padding: 0,
                  border: "none",
                  borderRadius: "50%",
                  background: "conic-gradient(red, yellow, lime, cyan, blue, magenta, red)",
                  cursor: "pointer",
                }}
                onChange={(e) => {
                  onPatch({ color: e.currentTarget.value });
                }}
              />
            </label>
          </Group>
        )}
      </Picker>
      {onEdit !== undefined && (
        <Tool label="Edit" onClick={onEdit}>
          {icon(IconPencil)}
        </Tool>
      )}
      {cards && (
        <Picker label="Text align" icon={IconAlignLeft}>
          {(close) => (
            <Group gap={2} wrap="nowrap">
              {ALIGNS.map((a) => (
                <Tool
                  key={a.align}
                  label={a.label}
                  pressed={(same("align") ?? "left") === a.align}
                  onClick={() => {
                    onPatch({ align: a.align });
                    close();
                  }}
                >
                  {icon(a.icon)}
                </Tool>
              ))}
            </Group>
          )}
        </Picker>
      )}
      {cards && (
        <Picker label="Shape" icon={IconTriangleSquareCircle}>
          {(close) => (
            <Group gap={2} wrap="nowrap">
              {SHAPES.map((s) => (
                <Tool
                  key={s.shape}
                  label={s.label}
                  pressed={(same("shape") ?? DEFAULT_SHAPE) === s.shape}
                  onClick={() => {
                    onPatch({ shape: s.shape });
                    close();
                  }}
                >
                  <svg viewBox="-2 -2 28 20" width="1.375rem" height="1.125rem" aria-hidden>
                    <path
                      d={shapePath(s.shape, 24, 16)}
                      fill="none"
                      stroke="currentColor"
                      strokeWidth={1.5}
                    />
                    {shapeDetail(s.shape, 24, 16) !== null && (
                      <path
                        d={shapeDetail(s.shape, 24, 16) ?? ""}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={1.5}
                      />
                    )}
                  </svg>
                </Tool>
              ))}
            </Group>
          )}
        </Picker>
      )}
      <Picker label="Outline" icon={IconBorderStyle2}>
        {(close) => (
          <Group gap={2} wrap="nowrap">
            {OUTLINES.map((o) => (
              <Tool
                key={o.outline}
                label={o.label}
                pressed={(same("outline") ?? "solid") === o.outline}
                onClick={() => {
                  onPatch({ outline: o.outline });
                  close();
                }}
              >
                {icon(o.icon)}
              </Tool>
            ))}
          </Group>
        )}
      </Picker>
    </Group>
  );
}

function Tool({
  label,
  pressed,
  onClick,
  children,
}: {
  label: string;
  pressed?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Tooltip label={label} openDelay={300}>
      <ActionIcon
        variant={pressed === true ? "light" : "subtle"}
        color="gray"
        size="lg"
        aria-label={label}
        aria-pressed={pressed}
        onClick={onClick}
      >
        {children}
      </ActionIcon>
    </Tooltip>
  );
}

/** A toolbar button that opens its choices below it. */
function Picker({
  label,
  icon: I,
  children,
}: {
  label: string;
  icon: Icon;
  children: (close: () => void) => ReactNode;
}) {
  const [opened, setOpened] = useState(false);
  const close = () => {
    setOpened(false);
  };
  return (
    <Popover opened={opened} onChange={setOpened} position="bottom" shadow="md" withinPortal>
      <Popover.Target>
        <Tooltip label={label} openDelay={300} disabled={opened}>
          <ActionIcon
            variant={opened ? "light" : "subtle"}
            color="gray"
            size="lg"
            aria-label={label}
            aria-expanded={opened}
            onClick={() => {
              setOpened((o) => !o);
            }}
          >
            {icon(I)}
          </ActionIcon>
        </Tooltip>
      </Popover.Target>
      <Popover.Dropdown p={4} aria-label={label} role="dialog">
        {children(close)}
      </Popover.Dropdown>
    </Popover>
  );
}
