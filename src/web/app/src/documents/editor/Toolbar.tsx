// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Button,
  Divider,
  FileButton,
  Group,
  Menu,
  Modal,
  NumberInput,
  Popover,
  SegmentedControl,
  Select,
  SimpleGrid,
  Stack,
  Table,
  Tabs,
  Text,
  TextInput,
  Tooltip,
  UnstyledButton,
} from "@mantine/core";
import { useElementSize } from "@mantine/hooks";
import { useQuery } from "@tanstack/react-query";
import {
  IconArrowBackUp,
  IconArrowForwardUp,
  IconAt,
  IconBlockquote,
  IconBold,
  IconCalendarTime,
  IconChevronDown,
  IconClearFormatting,
  IconCode,
  IconDots,
  IconHelp,
  IconHighlight,
  IconIndentDecrease,
  IconIndentIncrease,
  IconInfoCircle,
  IconItalic,
  IconKeyboard,
  IconLayoutNavbarCollapse,
  IconLink,
  IconList,
  IconListCheck,
  IconListDetails,
  IconListNumbers,
  IconMaximize,
  IconMinimize,
  IconMoodSmile,
  IconPaperclip,
  IconPhoto,
  IconPlus,
  IconSeparator,
  IconSourceCode,
  IconStrikethrough,
  IconSubscript,
  IconSuperscript,
  IconTable,
  IconUnderline,
} from "@tabler/icons-react";
import { useState, type ReactNode, type RefObject } from "react";
import {
  attachmentsQueryOptions,
  organizationItemsQueryOptions,
  uploadAttachments,
  type OrganizationItem,
} from "../../passwords/queries";
import * as cmd from "./commands";
import type { SourceHandle } from "./MarkdownSource";
import classes from "./Editor.module.css";

export type EditorView = "rich" | "split" | "markdown";

const STYLES = [
  "Paragraph",
  "Heading 1",
  "Heading 2",
  "Heading 3",
  "Heading 4",
  "Heading 5",
  "Heading 6",
];

/** Common emoji, by the `:name:` that writes them. */
const EMOJI: [string, string][] = [
  ["smile", "😄"],
  ["thumbsup", "👍"],
  ["thumbsdown", "👎"],
  ["warning", "⚠️"],
  ["white_check_mark", "✅"],
  ["x", "❌"],
  ["heavy_check_mark", "✔️"],
  ["exclamation", "❗"],
  ["question", "❓"],
  ["bulb", "💡"],
  ["lock", "🔒"],
  ["key", "🔑"],
  ["computer", "💻"],
  ["wrench", "🔧"],
  ["fire", "🔥"],
  ["rocket", "🚀"],
  ["memo", "📝"],
  ["calendar", "📅"],
  ["phone", "📞"],
  ["email", "📧"],
  ["link", "🔗"],
  ["star", "⭐"],
  ["construction", "🚧"],
  ["no_entry", "⛔"],
];

/** Where an item's page is, for a link to it; locations have none. */
export function itemPath(organization: string, item: OrganizationItem): string | null {
  if (item.short_id === null) return null;
  if (item.item_type === "password") {
    return `/organizations/${organization}/passwords/${String(item.short_id)}`;
  }
  if (item.item_type === "document") {
    return `/organizations/${organization}/documents/${String(item.short_id)}`;
  }
  return null;
}

/** "Bold (Ctrl+B)". */
function tip(label: string, shortcut?: string) {
  return shortcut === undefined ? label : `${label} (${shortcut})`;
}

function Tool({
  label,
  shortcut,
  icon,
  onClick,
  disabled,
  active,
}: {
  label: string;
  shortcut?: string;
  icon: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  active?: boolean;
}) {
  return (
    <Tooltip label={tip(label, shortcut)} openDelay={400}>
      <ActionIcon
        variant={active === true ? "light" : "subtle"}
        color="gray"
        aria-label={label}
        aria-pressed={active}
        disabled={disabled}
        onMouseDown={(e) => {
          // Keep the editor's selection.
          e.preventDefault();
        }}
        onClick={onClick}
      >
        {icon}
      </ActionIcon>
    </Tooltip>
  );
}

const icon = (I: typeof IconBold) => <I aria-hidden size="1.125rem" stroke={1.8} />;

/**
 * The editor's toolbar, in the groups History, Style, Text, Lists, Blocks,
 * Insert and View. Narrow, Lists, Blocks and Insert fold into one menu.
 */
export function Toolbar({
  source,
  organization,
  document,
  view,
  onView,
  fullScreen,
  onFullScreen,
  headingLevel,
  readOnly,
  insertOpened,
  onInsertOpened,
  linkOpened,
  onLinkOpened,
}: {
  source: RefObject<SourceHandle | null>;
  /** The organization's short id. */
  organization: string;
  /** The document's id, for its attachments. */
  document: string;
  view: EditorView;
  onView: (view: EditorView) => void;
  fullScreen: boolean;
  onFullScreen: (on: boolean) => void;
  /** The heading level of the line the cursor is on; 0 for a paragraph. */
  headingLevel: number;
  readOnly: boolean;
  insertOpened: boolean;
  onInsertOpened: (opened: boolean) => void;
  linkOpened: boolean;
  onLinkOpened: (opened: boolean) => void;
}) {
  const { ref, width } = useElementSize();
  // Under about 52rem the toolbar would wrap: fold the middle groups instead.
  const compact = width > 0 && width < 52 * 16;
  const [helpOpened, setHelpOpened] = useState(false);
  const run = (command: (sel: cmd.Selection) => cmd.Change) => {
    source.current?.apply(command);
  };
  const wrap = (before: string, after: string, placeholder?: string) => () => {
    run((s) => cmd.wrap(s, before, after, placeholder));
  };
  const disabled = readOnly;

  const listItems: { label: string; shortcut?: string; icon: ReactNode; run: () => void }[] = [
    {
      label: "Bullet list",
      shortcut: "Ctrl+Shift+8",
      icon: icon(IconList),
      run: () => {
        run((s) => cmd.list(s, "bullet"));
      },
    },
    {
      label: "Numbered list",
      shortcut: "Ctrl+Shift+7",
      icon: icon(IconListNumbers),
      run: () => {
        run((s) => cmd.list(s, "numbered"));
      },
    },
    {
      label: "Task list",
      shortcut: "Ctrl+Shift+9",
      icon: icon(IconListCheck),
      run: () => {
        run((s) => cmd.list(s, "task"));
      },
    },
    {
      label: "Outdent",
      shortcut: "Shift+Tab",
      icon: icon(IconIndentDecrease),
      run: () => {
        run((s) => cmd.indent(s, true));
      },
    },
    {
      label: "Indent",
      shortcut: "Tab",
      icon: icon(IconIndentIncrease),
      run: () => {
        run((s) => cmd.indent(s));
      },
    },
  ];
  const blockItems: typeof listItems = [
    {
      label: "Quote",
      shortcut: "Ctrl+Shift+B",
      icon: icon(IconBlockquote),
      run: () => {
        run(cmd.quote);
      },
    },
    {
      label: "Code block",
      shortcut: "Ctrl+Alt+C",
      icon: icon(IconSourceCode),
      run: () => {
        run((s) => cmd.codeBlock(s));
      },
    },
    {
      label: "Callout",
      icon: icon(IconInfoCircle),
      run: () => {
        run((s) => cmd.callout(s));
      },
    },
    {
      label: "Divider",
      icon: icon(IconSeparator),
      run: () => {
        run((s) => cmd.insertBlock(s, "---"));
      },
    },
  ];

  return (
    <div ref={ref} className={classes.toolbar} role="toolbar" aria-label="Formatting">
      <Group gap={2} wrap="nowrap">
        <Tool
          label="Undo"
          shortcut="Ctrl+Z"
          icon={icon(IconArrowBackUp)}
          disabled={disabled}
          onClick={() => source.current?.undo()}
        />
        <Tool
          label="Redo"
          shortcut="Ctrl+Shift+Z"
          icon={icon(IconArrowForwardUp)}
          disabled={disabled}
          onClick={() => source.current?.redo()}
        />
      </Group>
      <Divider orientation="vertical" />
      <Menu position="bottom-start" disabled={disabled}>
        <Menu.Target>
          <Button
            variant="subtle"
            color="gray"
            size="compact-sm"
            rightSection={<IconChevronDown aria-hidden size="0.875rem" />}
            aria-label={`Paragraph style: ${STYLES[headingLevel] ?? "Paragraph"}`}
            disabled={disabled}
            className={classes.styleButton}
          >
            {STYLES[headingLevel] ?? "Paragraph"}
          </Button>
        </Menu.Target>
        <Menu.Dropdown>
          {STYLES.map((name, level) => (
            <Menu.Item
              key={name}
              rightSection={
                <Text size="xs" c="dimmed">
                  {level === 0 ? "Ctrl+Alt+0" : "#".repeat(level)}
                </Text>
              }
              onClick={() => {
                run((s) => cmd.heading(s, level));
              }}
            >
              {name}
            </Menu.Item>
          ))}
        </Menu.Dropdown>
      </Menu>
      <Divider orientation="vertical" />
      <Group gap={2} wrap="nowrap">
        <Tool label="Bold" shortcut="Ctrl+B" icon={icon(IconBold)} disabled={disabled} onClick={wrap("**", "**")} />
        <Tool label="Italic" shortcut="Ctrl+I" icon={icon(IconItalic)} disabled={disabled} onClick={wrap("*", "*")} />
        <Tool
          label="Strikethrough"
          shortcut="Ctrl+Shift+X"
          icon={icon(IconStrikethrough)}
          disabled={disabled}
          onClick={wrap("~~", "~~")}
        />
        <Tool
          label="Inline code"
          shortcut="Ctrl+E"
          icon={icon(IconCode)}
          disabled={disabled}
          onClick={wrap("`", "`", "code")}
        />
        <Tool label="Highlight" icon={icon(IconHighlight)} disabled={disabled} onClick={wrap("==", "==")} />
        <Menu position="bottom-start" disabled={disabled}>
          <Menu.Target>
            <ActionIcon variant="subtle" color="gray" aria-label="More text formats" disabled={disabled}>
              {icon(IconDots)}
            </ActionIcon>
          </Menu.Target>
          <Menu.Dropdown>
            <Menu.Item leftSection={icon(IconUnderline)} rightSection={<Kbd>Ctrl+U</Kbd>} onClick={wrap("<u>", "</u>")}>
              Underline
            </Menu.Item>
            <Menu.Item leftSection={icon(IconSuperscript)} onClick={wrap("<sup>", "</sup>")}>
              Superscript
            </Menu.Item>
            <Menu.Item leftSection={icon(IconSubscript)} onClick={wrap("<sub>", "</sub>")}>
              Subscript
            </Menu.Item>
            <Menu.Item leftSection={icon(IconKeyboard)} onClick={wrap("<kbd>", "</kbd>", "Ctrl")}>
              Keyboard key
            </Menu.Item>
            <Menu.Divider />
            <Menu.Item
              leftSection={icon(IconClearFormatting)}
              rightSection={<Kbd>Ctrl+\</Kbd>}
              onClick={() => {
                run(cmd.clearFormatting);
              }}
            >
              Clear formatting
            </Menu.Item>
          </Menu.Dropdown>
        </Menu>
      </Group>
      <Divider orientation="vertical" />
      {compact ? (
        <Menu position="bottom-start" disabled={disabled}>
          <Menu.Target>
            <ActionIcon variant="subtle" color="gray" aria-label="Lists, blocks and more" disabled={disabled}>
              {icon(IconListDetails)}
            </ActionIcon>
          </Menu.Target>
          <Menu.Dropdown>
            <Menu.Label>Lists</Menu.Label>
            {listItems.map((i) => (
              <Menu.Item key={i.label} leftSection={i.icon} onClick={i.run}>
                {i.label}
              </Menu.Item>
            ))}
            <Menu.Label>Blocks</Menu.Label>
            {blockItems.map((i) => (
              <Menu.Item key={i.label} leftSection={i.icon} onClick={i.run}>
                {i.label}
              </Menu.Item>
            ))}
          </Menu.Dropdown>
        </Menu>
      ) : (
        <>
          <Group gap={2} wrap="nowrap">
            {listItems.map((i) => (
              <Tool key={i.label} label={i.label} shortcut={i.shortcut} icon={i.icon} disabled={disabled} onClick={i.run} />
            ))}
          </Group>
          <Divider orientation="vertical" />
          <Group gap={2} wrap="nowrap">
            {blockItems.map((i) => (
              <Tool key={i.label} label={i.label} shortcut={i.shortcut} icon={i.icon} disabled={disabled} onClick={i.run} />
            ))}
          </Group>
        </>
      )}
      <Divider orientation="vertical" />
      <Group gap={2} wrap="nowrap">
        <LinkTool
          organization={organization}
          source={source}
          disabled={disabled}
          opened={linkOpened}
          onOpened={onLinkOpened}
        />
        {!compact && (
          <>
            <ImageTool document={document} source={source} disabled={disabled} />
            <TableTool source={source} disabled={disabled} />
            <AttachTool document={document} source={source} disabled={disabled} />
            <ItemTool organization={organization} source={source} disabled={disabled} />
          </>
        )}
        <InsertMenu
          organization={organization}
          source={source}
          disabled={disabled}
          opened={insertOpened}
          onOpened={onInsertOpened}
        />
      </Group>
      <div className={classes.toolbarEnd}>
        <SegmentedControl
          size="xs"
          aria-label="Editor view (Ctrl+Alt+M)"
          value={view}
          onChange={(v) => {
            onView(v);
          }}
          data={[
            { value: "rich", label: "Rich", disabled: true },
            { value: "split", label: "Split" },
            { value: "markdown", label: "Markdown" },
          ]}
        />
        <Tool
          label="Markdown help"
          icon={icon(IconHelp)}
          onClick={() => {
            setHelpOpened(true);
          }}
        />
        <Tool
          label={fullScreen ? "Exit full screen" : "Full screen"}
          icon={icon(fullScreen ? IconMinimize : IconMaximize)}
          onClick={() => {
            onFullScreen(!fullScreen);
          }}
        />
      </div>
      <Help
        opened={helpOpened}
        onClose={() => {
          setHelpOpened(false);
        }}
      />
    </div>
  );
}

function Kbd({ children }: { children: ReactNode }) {
  return (
    <Text size="xs" c="dimmed">
      {children}
    </Text>
  );
}

/** A link: to a web address, or to an item of this organization. */
function LinkTool({
  organization,
  source,
  disabled,
  opened,
  onOpened,
}: {
  organization: string;
  source: RefObject<SourceHandle | null>;
  disabled: boolean;
  opened: boolean;
  onOpened: (opened: boolean) => void;
}) {
  const [url, setUrl] = useState("https://");
  const [text, setText] = useState("");
  const close = () => {
    onOpened(false);
    setUrl("https://");
    setText("");
    source.current?.focus();
  };
  return (
    <Popover opened={opened} onChange={onOpened} position="bottom" width="22rem" trapFocus withArrow>
      <Popover.Target>
        <Tooltip label={tip("Link", "Ctrl+K")} openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Link"
            disabled={disabled}
            onMouseDown={(e) => {
              e.preventDefault();
            }}
            onClick={() => {
              const sel = source.current?.selection();
              setText(sel === undefined ? "" : sel.doc.slice(sel.from, sel.to));
              onOpened(!opened);
            }}
          >
            {icon(IconLink)}
          </ActionIcon>
        </Tooltip>
      </Popover.Target>
      <Popover.Dropdown>
        <Tabs defaultValue="web">
          <Tabs.List mb="sm">
            <Tabs.Tab value="web">Web address</Tabs.Tab>
            <Tabs.Tab value="item">Papyrus item</Tabs.Tab>
          </Tabs.List>
          <Tabs.Panel value="web">
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const target = url.trim();
                if (target === "" || target === "https://") return;
                source.current?.apply((s) => cmd.link(s, target, text.trim() === "" ? undefined : text.trim()));
                close();
              }}
            >
              <Stack gap="sm">
                <TextInput
                  label="Address"
                  value={url}
                  onChange={(e) => {
                    setUrl(e.currentTarget.value);
                  }}
                  data-autofocus
                />
                <TextInput
                  label="Text"
                  placeholder="The address"
                  value={text}
                  onChange={(e) => {
                    setText(e.currentTarget.value);
                  }}
                />
                <Group justify="flex-end" gap="sm">
                  <Button variant="default" onClick={close}>
                    Cancel
                  </Button>
                  <Button type="submit">Insert Link</Button>
                </Group>
              </Stack>
            </form>
          </Tabs.Panel>
          <Tabs.Panel value="item">
            <ItemPicker
              organization={organization}
              onPick={(item, path) => {
                source.current?.apply((s) =>
                  cmd.link(s, path, text.trim() === "" ? item.name : text.trim()),
                );
                close();
              }}
            />
          </Tabs.Panel>
        </Tabs>
      </Popover.Dropdown>
    </Popover>
  );
}

/** A search over the organization's items that have pages of their own. */
function ItemPicker({
  organization,
  onPick,
}: {
  organization: string;
  onPick: (item: OrganizationItem, path: string) => void;
}) {
  const items = useQuery(organizationItemsQueryOptions(organization));
  const byKey = new Map<string, { item: OrganizationItem; path: string }>();
  const groups = new Map<string, { value: string; label: string }[]>();
  for (const item of items.data ?? []) {
    const path = itemPath(organization, item);
    if (path === null || item.archived) continue;
    const key = `${item.item_type}:${item.item_id}`;
    byKey.set(key, { item, path });
    const group = item.item_type === "password" ? "Passwords" : "Documents";
    const list = groups.get(group) ?? [];
    list.push({ value: key, label: item.detail === "" ? item.name : `${item.name} (${item.detail})` });
    groups.set(group, list);
  }
  return (
    <Select
      label="Item"
      placeholder={items.isPending ? "Loading…" : "Search this organization"}
      data={[...groups].map(([group, list]) => ({ group, items: list }))}
      searchable
      nothingFoundMessage="Nothing in this organization"
      value={null}
      comboboxProps={{ withinPortal: false }}
      onChange={(value) => {
        const picked = value === null ? undefined : byKey.get(value);
        if (picked !== undefined) onPick(picked.item, picked.path);
      }}
    />
  );
}

function ItemTool({
  organization,
  source,
  disabled,
}: {
  organization: string;
  source: RefObject<SourceHandle | null>;
  disabled: boolean;
}) {
  const [opened, setOpened] = useState(false);
  return (
    <Popover opened={opened} onChange={setOpened} position="bottom" width="22rem" trapFocus withArrow>
      <Popover.Target>
        <Tooltip label="Link to a Papyrus item" openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Link to a Papyrus item"
            disabled={disabled}
            onMouseDown={(e) => {
              e.preventDefault();
            }}
            onClick={() => {
              setOpened((o) => !o);
            }}
          >
            {icon(IconAt)}
          </ActionIcon>
        </Tooltip>
      </Popover.Target>
      <Popover.Dropdown>
        <ItemPicker
          organization={organization}
          onPick={(item, path) => {
            source.current?.apply((s) => cmd.link(s, path, item.name));
            setOpened(false);
          }}
        />
      </Popover.Dropdown>
    </Popover>
  );
}

const IMAGE_NAME = /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i;

/** An image: one of the document's attachments, or a web address. */
function ImageTool({
  document,
  source,
  disabled,
}: {
  document: string;
  source: RefObject<SourceHandle | null>;
  disabled: boolean;
}) {
  const [opened, setOpened] = useState(false);
  const [src, setSrc] = useState("");
  const [alt, setAlt] = useState("");
  const [caption, setCaption] = useState("");
  const [width, setWidth] = useState<number | string>("");
  const attachments = useQuery({ ...attachmentsQueryOptions({ document }), enabled: opened });
  const images = (attachments.data ?? []).filter(
    (a) => a.content_type.startsWith("image/") || IMAGE_NAME.test(a.name),
  );
  const close = () => {
    setOpened(false);
    setSrc("");
    setAlt("");
    setCaption("");
    setWidth("");
  };
  return (
    <Popover opened={opened} onChange={setOpened} position="bottom" width="22rem" trapFocus withArrow>
      <Popover.Target>
        <Tooltip label="Image" openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Image"
            disabled={disabled}
            onMouseDown={(e) => {
              e.preventDefault();
            }}
            onClick={() => {
              setOpened((o) => !o);
            }}
          >
            {icon(IconPhoto)}
          </ActionIcon>
        </Tooltip>
      </Popover.Target>
      <Popover.Dropdown>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (src.trim() === "") return;
            source.current?.apply((s) =>
              cmd.image(s, src.trim(), {
                alt,
                caption,
                width: typeof width === "number" ? width : undefined,
              }),
            );
            close();
          }}
        >
          <Stack gap="sm">
            {images.length > 0 && (
              <Select
                label="Attached image"
                placeholder="Pick one"
                data={images.map((a) => ({ value: a.download_url, label: a.name }))}
                value={images.some((a) => a.download_url === src) ? src : null}
                comboboxProps={{ withinPortal: false }}
                onChange={(v) => {
                  if (v === null) return;
                  setSrc(v);
                  if (alt === "") {
                    const a = images.find((i) => i.download_url === v);
                    setAlt(a?.name.replace(/\.[^.]+$/, "") ?? "");
                  }
                }}
              />
            )}
            <TextInput
              label="Address"
              placeholder="https://"
              value={src}
              onChange={(e) => {
                setSrc(e.currentTarget.value);
              }}
            />
            <TextInput
              label="Alt text"
              description="What the image shows, for those who cannot see it"
              value={alt}
              onChange={(e) => {
                setAlt(e.currentTarget.value);
              }}
            />
            <TextInput
              label="Caption"
              value={caption}
              onChange={(e) => {
                setCaption(e.currentTarget.value);
              }}
            />
            <NumberInput
              label="Width"
              description="In pixels; empty for its own width"
              min={16}
              max={4000}
              allowDecimal={false}
              value={width}
              onChange={setWidth}
            />
            <Group justify="flex-end" gap="sm">
              <Button variant="default" onClick={close}>
                Cancel
              </Button>
              <Button type="submit" disabled={src.trim() === ""}>
                Insert Image
              </Button>
            </Group>
          </Stack>
        </form>
      </Popover.Dropdown>
    </Popover>
  );
}

/** A table, its size picked on a grid. */
function TableTool({
  source,
  disabled,
}: {
  source: RefObject<SourceHandle | null>;
  disabled: boolean;
}) {
  const [opened, setOpened] = useState(false);
  const [hover, setHover] = useState({ rows: 0, columns: 0 });
  const SIZE = 8;
  return (
    <Popover opened={opened} onChange={setOpened} position="bottom" withArrow>
      <Popover.Target>
        <Tooltip label="Table" openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Table"
            disabled={disabled}
            onMouseDown={(e) => {
              e.preventDefault();
            }}
            onClick={() => {
              setOpened((o) => !o);
            }}
          >
            {icon(IconTable)}
          </ActionIcon>
        </Tooltip>
      </Popover.Target>
      <Popover.Dropdown>
        <Stack gap="xs">
          <div className={classes.tableGrid} role="grid" aria-label="Table size">
            {Array.from({ length: SIZE }, (_, r) => (
              <div key={r} role="row" className={classes.tableGridRow}>
                {Array.from({ length: SIZE }, (_, c) => (
                  <UnstyledButton
                    key={c}
                    role="gridcell"
                    aria-label={`${String(r + 1)} by ${String(c + 1)}`}
                    className={classes.tableCell}
                    data-active={r < hover.rows && c < hover.columns ? true : undefined}
                    onMouseEnter={() => {
                      setHover({ rows: r + 1, columns: c + 1 });
                    }}
                    onFocus={() => {
                      setHover({ rows: r + 1, columns: c + 1 });
                    }}
                    onClick={() => {
                      // The first row is the heading row.
                      source.current?.apply((s) => cmd.table(s, Math.max(1, r), c + 1));
                      setOpened(false);
                    }}
                  />
                ))}
              </div>
            ))}
          </div>
          <Text size="xs" c="dimmed" ta="center">
            {hover.rows === 0 ? "Pick a size" : `${String(hover.rows)} × ${String(hover.columns)}`}
          </Text>
        </Stack>
      </Popover.Dropdown>
    </Popover>
  );
}

/** Attaches a file to the document and links to it. */
function AttachTool({
  document,
  source,
  disabled,
}: {
  document: string;
  source: RefObject<SourceHandle | null>;
  disabled: boolean;
}) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const attachments = useQuery({ ...attachmentsQueryOptions({ document }), enabled: false });
  return (
    <>
      <FileButton
        onChange={(file) => {
          if (file === null) return;
          setBusy(true);
          setFailed(null);
          uploadAttachments({ document }, [file])
            .then(() => attachments.refetch())
            .then((list) => {
              const added = [...(list.data ?? [])].reverse().find((a) => a.name === file.name);
              if (added !== undefined) {
                source.current?.apply((s) =>
                  IMAGE_NAME.test(added.name)
                    ? cmd.image(s, added.download_url, { alt: added.name.replace(/\.[^.]+$/, "") })
                    : cmd.link(s, added.download_url, added.name),
                );
              }
            })
            .catch((e: unknown) => {
              setFailed(e instanceof Error ? e.message : "The file could not be attached.");
            })
            .finally(() => {
              setBusy(false);
            });
        }}
      >
        {(props) => (
          <Tooltip label={failed ?? "Attach file"} color={failed === null ? undefined : "red"} openDelay={400}>
            <ActionIcon
              {...props}
              variant="subtle"
              color={failed === null ? "gray" : "red"}
              aria-label="Attach file"
              disabled={disabled}
              loading={busy}
            >
              {icon(IconPaperclip)}
            </ActionIcon>
          </Tooltip>
        )}
      </FileButton>
    </>
  );
}

/** Insert: the rest of what can be added, also opened by "/" on an empty line. */
function InsertMenu({
  organization,
  source,
  disabled,
  opened,
  onOpened,
}: {
  organization: string;
  source: RefObject<SourceHandle | null>;
  disabled: boolean;
  opened: boolean;
  onOpened: (opened: boolean) => void;
}) {
  const [picking, setPicking] = useState<"item" | "emoji" | null>(null);
  const run = (command: (sel: cmd.Selection) => cmd.Change) => {
    source.current?.apply(command);
  };
  const now = () =>
    new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" }).format(new Date());
  return (
    <>
      <Menu opened={opened} onChange={onOpened} position="bottom-end" disabled={disabled}>
        <Menu.Target>
          <Button
            variant="subtle"
            color="gray"
            size="compact-sm"
            leftSection={<IconPlus aria-hidden size="1rem" />}
            rightSection={<IconChevronDown aria-hidden size="0.875rem" />}
            disabled={disabled}
            onMouseDown={(e) => {
              e.preventDefault();
            }}
          >
            Insert
          </Button>
        </Menu.Target>
        <Menu.Dropdown>
          <Menu.Item
            leftSection={icon(IconAt)}
            onClick={() => {
              setPicking("item");
            }}
          >
            Link to a Papyrus item
          </Menu.Item>
          <Menu.Item leftSection={icon(IconLayoutNavbarCollapse)} onClick={() => { run(cmd.details); }}>
            Collapsible section
          </Menu.Item>
          <Menu.Item leftSection={<Text size="xs">[^1]</Text>} onClick={() => { run(cmd.footnote); }}>
            Footnote
          </Menu.Item>
          <Menu.Item
            leftSection={icon(IconListDetails)}
            onClick={() => {
              run((s) => cmd.insertBlock(s, "[toc]"));
            }}
          >
            Table of contents
          </Menu.Item>
          <Menu.Item
            leftSection={icon(IconCalendarTime)}
            onClick={() => {
              run((s) => cmd.insertText(s, now()));
            }}
          >
            Date and time
          </Menu.Item>
          <Menu.Item
            leftSection={icon(IconMoodSmile)}
            onClick={() => {
              setPicking("emoji");
            }}
          >
            Emoji
          </Menu.Item>
          <Menu.Item leftSection={icon(IconCode)} onClick={() => { run(cmd.htmlBlock); }}>
            HTML block
          </Menu.Item>
          <Menu.Divider />
          <Menu.Label>Also in the toolbar</Menu.Label>
          <Menu.Item leftSection={icon(IconTable)} onClick={() => { run((s) => cmd.table(s, 2, 2)); }}>
            Table
          </Menu.Item>
          <Menu.Item leftSection={icon(IconSeparator)} onClick={() => { run((s) => cmd.insertBlock(s, "---")); }}>
            Divider
          </Menu.Item>
        </Menu.Dropdown>
      </Menu>
      <Modal
        opened={picking !== null}
        onClose={() => {
          setPicking(null);
          source.current?.focus();
        }}
        title={picking === "emoji" ? "Emoji" : "Link to a Papyrus item"}
      >
        {picking === "item" && (
          <ItemPicker
            organization={organization}
            onPick={(item, path) => {
              run((s) => cmd.link(s, path, item.name));
              setPicking(null);
            }}
          />
        )}
        {picking === "emoji" && (
          <SimpleGrid cols={8} spacing={4}>
            {EMOJI.map(([name, glyph]) => (
              <Tooltip key={name} label={`:${name}:`} openDelay={300}>
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  size="lg"
                  aria-label={name.replace(/_/g, " ")}
                  onClick={() => {
                    run((s) => cmd.insertText(s, `:${name}:`));
                    setPicking(null);
                  }}
                >
                  <span aria-hidden>{glyph}</span>
                </ActionIcon>
              </Tooltip>
            ))}
          </SimpleGrid>
        )}
      </Modal>
    </>
  );
}

const HELP: [string, string][] = [
  ["# Heading … ###### Heading", "Headings, levels 1 to 6"],
  ["**bold**  *italic*  ~~struck~~", "Emphasis"],
  ["`code`  ==highlight==", "Code and highlights"],
  ["- item  1. item  - [ ] task", "Lists; indent four spaces to nest"],
  ["> quote", "A quote"],
  ["> [!NOTE]  > [!WARNING]", "Callouts: NOTE, TIP, IMPORTANT, WARNING, CAUTION"],
  ["```bash … ```", "A code block, with its language"],
  ["[text](https://…)", "A link"],
  ["![alt](address)", "An image"],
  ["| a | b |  then  | --- | --- |", "A table"],
  ["[^1]  and  [^1]: note", "A footnote"],
  ["[toc]", "A list of the headings"],
  [":smile:", "An emoji"],
  ["---", "A divider"],
  ["<kbd> <u> <sup> <sub> <details>", "HTML, which is cleaned on save"],
];

function Help({ opened, onClose }: { opened: boolean; onClose: () => void }) {
  return (
    <Modal opened={opened} onClose={onClose} title="Markdown" size="lg">
      <Stack gap="sm">
        <Text size="sm">
          Documents are saved as Markdown. HTML is allowed where Markdown has no way to say
          something; scripts, styles and event handlers are removed when it is saved.
        </Text>
        <Table striped withTableBorder>
          <Table.Tbody>
            {HELP.map(([write, does]) => (
              <Table.Tr key={write}>
                <Table.Td ff="monospace" fz="sm">
                  {write}
                </Table.Td>
                <Table.Td fz="sm">{does}</Table.Td>
              </Table.Tr>
            ))}
          </Table.Tbody>
        </Table>
      </Stack>
    </Modal>
  );
}
