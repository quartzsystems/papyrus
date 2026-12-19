// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  ColorPicker,
  ColorSwatch,
  convertHsvaTo,
  Group,
  HueSlider,
  Menu,
  NumberInput,
  parseColor,
  Popover,
  Stack,
  Text,
  Tooltip,
  UnstyledButton,
} from "@mantine/core";
import {
  IconAlignCenter,
  IconAlignLeft,
  IconAlignRight,
  IconArrowAutofitHeight,
  IconArrowAutofitWidth,
  IconBorderStyle2,
  IconColorPicker,
  IconEyeOff,
  IconLayoutAlignBottom,
  IconLayoutAlignCenter,
  IconLayoutAlignLeft,
  IconLayoutAlignMiddle,
  IconLayoutAlignRight,
  IconLayoutAlignTop,
  IconLayoutColumns,
  IconLayoutDistributeHorizontal,
  IconLayoutDistributeVertical,
  IconLayoutGrid,
  IconLayoutRows,
  IconLine,
  IconLineDashed,
  IconLineDotted,
  IconPalette,
  IconPencil,
  IconTrash,
  IconTriangleSquareCircle,
  IconZoomScan,
  type Icon,
} from "@tabler/icons-react";
import { Fragment, useRef, useState, type ReactNode } from "react";
import {
  colorOf,
  COLORS,
  DEFAULT_SHAPE,
  SHAPES,
  shapeDetail,
  shapePath,
  type Arrangement,
  type CanvasNode,
  type NodeAlign,
  type NodeOutline,
} from "./nodes";
import classes from "./CanvasNodes.module.css";

/** What the toolbar changes on every selected node. */
export type NodePatch = Partial<
  Pick<CanvasNode, "color" | "align" | "shape" | "outline">
>;

const ALIGNS: readonly { align: NodeAlign; label: string; icon: Icon }[] = [
  { align: "left", label: "Align left", icon: IconAlignLeft },
  { align: "center", label: "Align center", icon: IconAlignCenter },
  { align: "right", label: "Align right", icon: IconAlignRight },
];

const OUTLINES: readonly { outline: NodeOutline; label: string; icon: Icon }[] =
  [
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

/** The ways to lay out a selection, in the menu's sections. */
const ARRANGEMENTS: readonly (readonly {
  how: Arrangement;
  label: string;
  icon: Icon;
}[])[] = [
  [
    { how: "left", label: "Align left", icon: IconLayoutAlignLeft },
    { how: "center", label: "Align center", icon: IconLayoutAlignCenter },
    { how: "right", label: "Align right", icon: IconLayoutAlignRight },
  ],
  [
    { how: "top", label: "Align top", icon: IconLayoutAlignTop },
    { how: "middle", label: "Align middle", icon: IconLayoutAlignMiddle },
    { how: "bottom", label: "Align bottom", icon: IconLayoutAlignBottom },
  ],
  [
    { how: "row", label: "Arrange in a row", icon: IconLayoutColumns },
    { how: "column", label: "Arrange in a column", icon: IconLayoutRows },
    { how: "grid", label: "Arrange in a grid", icon: IconLayoutGrid },
  ],
  [
    {
      how: "spread-x",
      label: "Distribute horizontal spacing",
      icon: IconLayoutDistributeVertical,
    },
    {
      how: "spread-y",
      label: "Distribute vertical spacing",
      icon: IconLayoutDistributeHorizontal,
    },
  ],
  [
    {
      how: "justify-x",
      label: "Justify horizontally",
      icon: IconArrowAutofitWidth,
    },
    {
      how: "justify-y",
      label: "Justify vertically",
      icon: IconArrowAutofitHeight,
    },
  ],
];

const icon = (I: Icon) => <I aria-hidden size="1.125rem" stroke={1.5} />;

/**
 * Above the selection: Delete, Color, Zoom to selection, Arrange, Edit, Text
 * Align, Shape and Outline, as far as they apply to what is selected.
 */
export function NodeToolbar({
  nodes,
  left,
  top,
  onDelete,
  onZoom,
  onArrange,
  onEdit,
  onPatch,
}: {
  nodes: readonly CanvasNode[];
  /** Where its bottom middle goes, in pixels on the surface. */
  left: number;
  top: number;
  onDelete: () => void;
  /** Shows the selection whole, in the middle of the screen. */
  onZoom: () => void;
  /** Lays out the selection, or what the group selected holds; absent when there is nothing to lay out. */
  onArrange?: (how: Arrangement) => void;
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
          <Palette
            current={same("color") ?? undefined}
            uniform={nodes.every((n) => n.color === first?.color)}
            onPick={(c, done) => {
              onPatch({ color: c });
              if (done) close();
            }}
          />
        )}
      </Picker>
      <Tool label="Zoom to selection" onClick={onZoom}>
        {icon(IconZoomScan)}
      </Tool>
      {onArrange !== undefined && (
        <Menu position="bottom-start" shadow="md" width="17rem" withinPortal>
          <Menu.Target>
            <Tooltip label="Arrange" openDelay={300}>
              <ActionIcon
                variant="subtle"
                color="gray"
                size="lg"
                aria-label="Arrange"
              >
                {icon(IconLayoutAlignLeft)}
              </ActionIcon>
            </Tooltip>
          </Menu.Target>
          <Menu.Dropdown aria-label="Arrange">
            {ARRANGEMENTS.map((section, i) => (
              <Fragment key={section[0]?.how}>
                {i > 0 && <Menu.Divider />}
                {section.map((a) => (
                  <Menu.Item
                    key={a.how}
                    leftSection={
                      <a.icon aria-hidden size="1rem" stroke={1.5} />
                    }
                    onClick={() => {
                      onArrange(a.how);
                    }}
                  >
                    {a.label}
                  </Menu.Item>
                ))}
              </Fragment>
            ))}
          </Menu.Dropdown>
        </Menu>
      )}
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
                  <svg
                    viewBox="-2 -2 28 20"
                    width="1.375rem"
                    height="1.125rem"
                    aria-hidden
                  >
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
    <Popover
      opened={opened}
      onChange={setOpened}
      position="bottom"
      shadow="md"
      withinPortal
    >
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

/** The named colours in a row, and the rainbow that opens the colour picker. */
function Palette({
  current,
  uniform,
  onPick,
}: {
  current: string | undefined;
  /** Every node selected has the same colour, `current`. */
  uniform: boolean;
  /** `done` when the choice is made, not still being dragged out. */
  onPick: (color: string | undefined, done: boolean) => void;
}) {
  const [custom, setCustom] = useState(false);
  const isCustom = uniform && current !== undefined && current.startsWith("#");
  return (
    <Group gap="sm" wrap="nowrap" p={6}>
      {[undefined, ...COLORS].map((c) => (
        <UnstyledButton
          key={c ?? "default"}
          className={classes.swatch}
          style={{ backgroundColor: colorOf(c) }}
          aria-label={c === undefined ? "Default color" : COLOR_NAMES[c]}
          aria-pressed={uniform && current === c}
          data-active={(uniform && current === c) || undefined}
          onClick={() => {
            onPick(c, true);
          }}
        />
      ))}
      <Popover
        opened={custom}
        onChange={setCustom}
        position="bottom-start"
        shadow="md"
        withinPortal={false}
      >
        <Popover.Target>
          <UnstyledButton
            className={[classes.swatch, classes.rainbow].join(" ")}
            aria-label="Custom color"
            aria-expanded={custom}
            aria-pressed={isCustom}
            data-active={isCustom || undefined}
            onClick={() => {
              setCustom((o) => !o);
            }}
          />
        </Popover.Target>
        <Popover.Dropdown p="sm" role="dialog" aria-label="Custom color">
          <CustomColor
            initial={isCustom ? current : undefined}
            onPick={(hex) => {
              onPick(hex, false);
            }}
          />
        </Popover.Dropdown>
      </Popover>
    </Group>
  );
}

type HsvaColor = ReturnType<typeof parseColor>;

const BLACK: HsvaColor = { h: 0, s: 0, v: 0, a: 1 };
const CHANNELS = [
  { key: "r", label: "R", name: "Red" },
  { key: "g", label: "G", name: "Green" },
  { key: "b", label: "B", name: "Blue" },
] as const;

/** The browser's eyedropper, where it has one. */
interface EyeDropperApi {
  open: () => Promise<{ sRGBHex: string }>;
}
const eyeDropper = (): (new () => EyeDropperApi) | undefined =>
  (window as unknown as { EyeDropper?: new () => EyeDropperApi }).EyeDropper;

/** Red, green and blue, 0 to 255, of a colour. */
function rgbOf(c: HsvaColor): { r: number; g: number; b: number } {
  const [r = 0, g = 0, b = 0] = (
    convertHsvaTo("rgb", c).match(/\d+/g) ?? []
  ).map(Number);
  return { r, g, b };
}

/**
 * Any colour: brightness and saturation in the square, the hue in the bar
 * beside the eyedropper and the colour as it is, or red, green and blue as
 * numbers.
 */
function CustomColor({
  initial,
  onPick,
}: {
  initial: string | undefined;
  onPick: (hex: string) => void;
}) {
  const [hsva, setHsva] = useState<HsvaColor>(() =>
    initial === undefined ? BLACK : parseColor(initial),
  );
  const now = useRef(hsva);
  const set = (next: HsvaColor, done: boolean) => {
    now.current = next;
    setHsva(next);
    if (done) onPick(convertHsvaTo("hex", next));
  };
  const hex = convertHsvaTo("hex", hsva);
  const rgb = rgbOf(hsva);
  const Dropper = eyeDropper();
  return (
    <Stack gap="sm" w="16rem">
      <ColorPicker
        value={hex}
        format="hex"
        fullWidth
        saturationLabel="Saturation and brightness"
        classNames={{ sliders: classes.hidden }}
        onChange={(v) => {
          // Black and grey have no hue of their own: keep the bar where it is.
          const p = parseColor(v);
          set(p.s === 0 || p.v === 0 ? { ...p, h: now.current.h } : p, false);
        }}
        onChangeEnd={() => {
          onPick(convertHsvaTo("hex", now.current));
        }}
      />
      <Group gap="sm" wrap="nowrap">
        {Dropper !== undefined && (
          <Tooltip label="Pick a colour from the screen" openDelay={300}>
            <ActionIcon
              variant="subtle"
              color="gray"
              aria-label="Pick a colour from the screen"
              onClick={() => {
                new Dropper().open().then(
                  (r) => {
                    set(parseColor(r.sRGBHex), true);
                  },
                  () => undefined,
                );
              }}
            >
              <IconColorPicker aria-hidden size="1.125rem" stroke={1.5} />
            </ActionIcon>
          </Tooltip>
        )}
        <ColorSwatch color={hex} size="2rem" withShadow={false} aria-hidden />
        <HueSlider
          style={{ flex: 1 }}
          value={hsva.h}
          aria-label="Hue"
          onChange={(h) => {
            set({ ...now.current, h }, false);
          }}
          onChangeEnd={(h) => {
            set({ ...now.current, h }, true);
          }}
        />
      </Group>
      <Group gap="xs" grow wrap="nowrap">
        {CHANNELS.map((c) => (
          <Stack key={c.key} gap={2} align="center">
            <NumberInput
              aria-label={c.name}
              value={rgb[c.key]}
              min={0}
              max={255}
              clampBehavior="strict"
              allowDecimal={false}
              allowNegative={false}
              hideControls
              size="xs"
              styles={{ input: { textAlign: "center" } }}
              onChange={(v) => {
                const n = typeof v === "number" ? v : Number(v);
                if (!Number.isFinite(n)) return;
                const next = { ...rgb, [c.key]: n };
                set(
                  parseColor(
                    `rgb(${String(next.r)}, ${String(next.g)}, ${String(next.b)})`,
                  ),
                  true,
                );
              }}
            />
            <Text size="xs" c="dimmed">
              {c.label}
            </Text>
          </Stack>
        ))}
      </Group>
    </Stack>
  );
}
