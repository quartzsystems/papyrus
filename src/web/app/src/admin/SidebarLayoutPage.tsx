// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Admin / Organization Sidebar: the headers of the sidebar inside an
// organization and the pages under each, for every organization (the
// default) or for one in its place.

import {
  ActionIcon,
  Alert,
  Box,
  Button,
  Center,
  Group,
  Loader,
  Menu,
  Paper,
  Select,
  SimpleGrid,
  Stack,
  Text,
  TextInput,
  Title,
  Tooltip,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconArrowDown,
  IconArrowUp,
  IconCheck,
  IconDots,
  IconEyeOff,
  IconHome,
  IconPlus,
  IconTrash,
} from "@tabler/icons-react";
import { useState, type ReactNode } from "react";
import { usePageTitle } from "../components/usePageTitle";
import {
  SIDEBAR_PAGE_ORDER,
  SIDEBAR_PAGES,
  type SidebarPage,
} from "../organizations/sections";
import {
  BUILT_IN_SIDEBAR,
  defaultSidebarQueryOptions,
  organizationSidebarQueryOptions,
  useResetOrganizationSidebar,
  useSaveDefaultSidebar,
  useSaveOrganizationSidebar,
  type SidebarHeader,
  type SidebarLayout,
} from "../organizations/sidebarQueries";
import { organizationsQueryOptions } from "./organizationsQuery";

const DEFAULT = "default";

export function SidebarLayoutPage() {
  usePageTitle("Organization Sidebar");
  const [scope, setScope] = useState<string>(DEFAULT);
  const organizations = useQuery(organizationsQueryOptions);
  const chosen = organizations.data?.find((o) => String(o.short_id) === scope);
  return (
    <Stack gap="lg">
      <Stack gap={4}>
        <Title order={1}>Organization Sidebar</Title>
        <Text size="sm" c="dimmed" maw="48rem">
          The headers in the sidebar inside an organization, and the pages under
          each. Every organization shows the default layout unless it has one of
          its own. Home is always first; a page under no header is not listed.
        </Text>
      </Stack>
      <Select
        label="Layout For"
        maw="24rem"
        searchable
        allowDeselect={false}
        value={scope}
        onChange={(v) => {
          setScope(v ?? DEFAULT);
        }}
        data={[
          { value: DEFAULT, label: "All organizations (default)" },
          ...(organizations.data ?? [])
            .filter((o) => o.archived_at === null)
            .map((o) => ({ value: String(o.short_id), label: o.name })),
        ]}
      />
      {scope === DEFAULT ? (
        <DefaultLayout />
      ) : (
        <OrganizationLayout
          key={scope}
          shortId={scope}
          name={chosen?.name ?? "This organization"}
        />
      )}
    </Stack>
  );
}

function Loading({ error }: { error: Error | null }) {
  if (error !== null) {
    return (
      <Alert
        color="red"
        variant="light"
        icon={<IconAlertCircle aria-hidden />}
        maw="48rem"
      >
        The layout could not be loaded. {error.message}
      </Alert>
    );
  }
  return (
    <Center py="xl" maw="48rem">
      <Loader size="sm" aria-label="Loading the layout" />
    </Center>
  );
}

function DefaultLayout() {
  const layout = useQuery(defaultSidebarQueryOptions);
  const save = useSaveDefaultSidebar();
  if (layout.data === undefined) return <Loading error={layout.error} />;
  return (
    <LayoutEditor
      saved={layout.data}
      pending={save.isPending}
      error={save.error}
      onSave={(l, done) => {
        save.mutate(l, { onSuccess: done });
      }}
      extra={(set) => (
        <Button
          variant="subtle"
          onClick={() => {
            set(BUILT_IN_SIDEBAR);
          }}
        >
          Use Built-in Layout
        </Button>
      )}
    />
  );
}

function OrganizationLayout({
  shortId,
  name,
}: {
  shortId: string;
  name: string;
}) {
  const layout = useQuery(organizationSidebarQueryOptions(shortId));
  const save = useSaveOrganizationSidebar(shortId);
  const reset = useResetOrganizationSidebar(shortId);
  const [customizing, setCustomizing] = useState(false);
  if (layout.data === undefined) return <Loading error={layout.error} />;
  const { customized, groups } = layout.data;
  if (!customized && !customizing) {
    return (
      <Stack gap="md" maw="48rem">
        <Alert variant="light" color="gray">
          {name} shows the default layout. Customize it to give {name} a layout
          of its own; later changes to the default will not apply to it.
        </Alert>
        <Group>
          <Button
            onClick={() => {
              setCustomizing(true);
            }}
          >
            Customize for {name}
          </Button>
        </Group>
        <Preview groups={groups} />
      </Stack>
    );
  }
  return (
    <LayoutEditor
      saved={{ groups }}
      // A new layout of its own can be saved as it starts: the default's copy.
      startDirty={!customized}
      pending={save.isPending || reset.isPending}
      error={save.error ?? reset.error}
      onSave={(l, done) => {
        save.mutate(l, {
          onSuccess: () => {
            setCustomizing(false);
            done();
          },
        });
      }}
      onCancel={
        customized
          ? undefined
          : () => {
              setCustomizing(false);
            }
      }
      extra={() =>
        customized && (
          <Button
            variant="subtle"
            color="red"
            loading={reset.isPending}
            onClick={() => {
              reset.mutate();
            }}
          >
            Use the Default Layout
          </Button>
        )
      }
    />
  );
}

interface Draft {
  /** For React's keys only: headers can share no name, but can be renamed. */
  key: number;
  title: string;
  items: SidebarPage[];
}

let nextKey = 1;
const draft = (layout: SidebarLayout): Draft[] =>
  layout.groups.map((g) => ({
    key: nextKey++,
    title: g.title,
    items: [...g.items],
  }));
const plain = (d: readonly Draft[]): SidebarLayout => ({
  groups: d.map((g) => ({ title: g.title.trim(), items: g.items })),
});

/** What is wrong with a header's name, if anything. */
function titleProblem(d: readonly Draft[], i: number): string | null {
  const title = d[i]?.title.trim() ?? "";
  if (title === "") return "Enter a name.";
  if (title.length > 60) return "At most 60 characters.";
  if (
    d.some(
      (g, j) => j < i && g.title.trim().toLowerCase() === title.toLowerCase(),
    )
  ) {
    return "Another header has this name.";
  }
  return null;
}

function LayoutEditor({
  saved,
  startDirty = false,
  pending,
  error,
  onSave,
  onCancel,
  extra,
}: {
  saved: SidebarLayout;
  startDirty?: boolean;
  pending: boolean;
  error: Error | null;
  onSave: (layout: SidebarLayout, done: () => void) => void;
  /** Leaves the editor; without it, Cancel goes back to what is saved. */
  onCancel?: () => void;
  /** More buttons; `set` replaces what is being edited. */
  extra?: (set: (layout: SidebarLayout) => void) => ReactNode;
}) {
  const [groups, setGroups] = useState<Draft[]>(() => draft(saved));
  const [justSaved, setJustSaved] = useState(false);
  const edit = (next: Draft[]) => {
    setGroups(next);
    setJustSaved(false);
  };
  const dirty =
    startDirty || JSON.stringify(plain(groups)) !== JSON.stringify(saved);
  const problems = groups.map((_, i) => titleProblem(groups, i));
  const valid = problems.every((p) => p === null);
  const shown = new Set(groups.flatMap((g) => g.items));
  const hidden = SIDEBAR_PAGE_ORDER.filter((p) => !shown.has(p));

  const update = (i: number, f: (g: Draft) => Draft) => {
    edit(groups.map((g, j) => (j === i ? f(g) : g)));
  };
  const swap = <T,>(list: readonly T[], a: number, b: number): T[] => {
    const out = [...list];
    const [x, y] = [out[a], out[b]];
    if (x === undefined || y === undefined) return out;
    out[a] = y;
    out[b] = x;
    return out;
  };
  /** Takes `page` out of every header, then puts it at the end of header `to`. */
  const place = (page: SidebarPage, to: number | null) => {
    edit(
      groups.map((g, j) => ({
        ...g,
        items: [
          ...g.items.filter((p) => p !== page),
          ...(j === to ? [page] : []),
        ],
      })),
    );
  };
  const addHeader = () => {
    let n = 1;
    let title = "New Header";
    while (
      groups.some((g) => g.title.trim().toLowerCase() === title.toLowerCase())
    ) {
      n += 1;
      title = `New Header ${String(n)}`;
    }
    edit([...groups, { key: nextKey++, title, items: [] }]);
  };

  return (
    <SimpleGrid cols={{ base: 1, md: 2 }} spacing="lg" maw="64rem">
      <Stack gap="md">
        {error !== null && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {error.message}
          </Alert>
        )}
        {groups.map((g, i) => (
          <Paper
            key={g.key}
            withBorder
            p="sm"
            component="section"
            aria-label={`Header ${g.title}`}
          >
            <Stack gap="xs">
              <Group gap="xs" wrap="nowrap" align="flex-start">
                <TextInput
                  style={{ flex: 1 }}
                  aria-label="Header name"
                  value={g.title}
                  error={problems[i]}
                  onChange={(e) => {
                    const title = e.currentTarget.value;
                    update(i, (x) => ({ ...x, title }));
                  }}
                />
                <Tooltip label="Move header up" openDelay={400}>
                  <ActionIcon
                    variant="subtle"
                    color="gray"
                    size="lg"
                    aria-label={`Move ${g.title} up`}
                    disabled={i === 0}
                    onClick={() => {
                      edit(swap(groups, i, i - 1));
                    }}
                  >
                    <IconArrowUp aria-hidden size="1rem" />
                  </ActionIcon>
                </Tooltip>
                <Tooltip label="Move header down" openDelay={400}>
                  <ActionIcon
                    variant="subtle"
                    color="gray"
                    size="lg"
                    aria-label={`Move ${g.title} down`}
                    disabled={i === groups.length - 1}
                    onClick={() => {
                      edit(swap(groups, i, i + 1));
                    }}
                  >
                    <IconArrowDown aria-hidden size="1rem" />
                  </ActionIcon>
                </Tooltip>
                <Tooltip
                  label="Remove header; its pages are hidden"
                  openDelay={400}
                >
                  <ActionIcon
                    variant="subtle"
                    color="red"
                    size="lg"
                    aria-label={`Remove ${g.title}`}
                    onClick={() => {
                      edit(groups.filter((_, j) => j !== i));
                    }}
                  >
                    <IconTrash aria-hidden size="1rem" />
                  </ActionIcon>
                </Tooltip>
              </Group>
              {g.items.length === 0 && (
                <Text size="xs" c="dimmed">
                  No pages: the header is not shown.
                </Text>
              )}
              <Stack
                gap={2}
                component="ul"
                style={{ listStyle: "none", padding: 0, margin: 0 }}
              >
                {g.items.map((page, k) => {
                  const { label, icon: Icon } = SIDEBAR_PAGES[page];
                  return (
                    <Group
                      key={page}
                      component="li"
                      gap="xs"
                      wrap="nowrap"
                      pl="xs"
                    >
                      <Icon aria-hidden size="1rem" stroke={1.5} />
                      <Text size="sm" style={{ flex: 1 }}>
                        {label}
                      </Text>
                      <ActionIcon
                        variant="subtle"
                        color="gray"
                        aria-label={`Move ${label} up`}
                        disabled={k === 0}
                        onClick={() => {
                          update(i, (x) => ({
                            ...x,
                            items: swap(x.items, k, k - 1),
                          }));
                        }}
                      >
                        <IconArrowUp aria-hidden size="0.875rem" />
                      </ActionIcon>
                      <ActionIcon
                        variant="subtle"
                        color="gray"
                        aria-label={`Move ${label} down`}
                        disabled={k === g.items.length - 1}
                        onClick={() => {
                          update(i, (x) => ({
                            ...x,
                            items: swap(x.items, k, k + 1),
                          }));
                        }}
                      >
                        <IconArrowDown aria-hidden size="0.875rem" />
                      </ActionIcon>
                      <Menu position="bottom-end">
                        <Menu.Target>
                          <ActionIcon
                            variant="subtle"
                            color="gray"
                            aria-label={`More for ${label}`}
                          >
                            <IconDots aria-hidden size="0.875rem" />
                          </ActionIcon>
                        </Menu.Target>
                        <Menu.Dropdown>
                          {groups.length > 1 && (
                            <Menu.Label>Move to</Menu.Label>
                          )}
                          {groups.map((other, j) =>
                            j === i ? null : (
                              <Menu.Item
                                key={other.key}
                                onClick={() => {
                                  place(page, j);
                                }}
                              >
                                {other.title.trim() === ""
                                  ? "(no name)"
                                  : other.title}
                              </Menu.Item>
                            ),
                          )}
                          <Menu.Item
                            leftSection={
                              <IconEyeOff aria-hidden size="0.875rem" />
                            }
                            onClick={() => {
                              place(page, null);
                            }}
                          >
                            Hide
                          </Menu.Item>
                        </Menu.Dropdown>
                      </Menu>
                    </Group>
                  );
                })}
              </Stack>
            </Stack>
          </Paper>
        ))}
        <Group>
          <Button
            variant="default"
            leftSection={<IconPlus aria-hidden size="1rem" />}
            disabled={groups.length >= 20}
            onClick={addHeader}
          >
            Add Header
          </Button>
        </Group>

        <Paper withBorder p="sm" component="section" aria-label="Hidden pages">
          <Stack gap="xs">
            <Title order={2} size="h5">
              Hidden Pages
            </Title>
            {hidden.length === 0 ? (
              <Text size="xs" c="dimmed">
                Every page is listed.
              </Text>
            ) : (
              <Stack
                gap={2}
                component="ul"
                style={{ listStyle: "none", padding: 0, margin: 0 }}
              >
                {hidden.map((page) => {
                  const { label, icon: Icon } = SIDEBAR_PAGES[page];
                  return (
                    <Group
                      key={page}
                      component="li"
                      gap="xs"
                      wrap="nowrap"
                      pl="xs"
                    >
                      <Icon aria-hidden size="1rem" stroke={1.5} />
                      <Text size="sm" c="dimmed" style={{ flex: 1 }}>
                        {label}
                      </Text>
                      <Menu
                        position="bottom-end"
                        disabled={groups.length === 0}
                      >
                        <Menu.Target>
                          <Button
                            variant="subtle"
                            size="compact-sm"
                            disabled={groups.length === 0}
                            aria-label={`Show ${label}`}
                          >
                            Show
                          </Button>
                        </Menu.Target>
                        <Menu.Dropdown>
                          <Menu.Label>Under</Menu.Label>
                          {groups.map((g, j) => (
                            <Menu.Item
                              key={g.key}
                              onClick={() => {
                                place(page, j);
                              }}
                            >
                              {g.title.trim() === "" ? "(no name)" : g.title}
                            </Menu.Item>
                          ))}
                        </Menu.Dropdown>
                      </Menu>
                    </Group>
                  );
                })}
              </Stack>
            )}
          </Stack>
        </Paper>

        <Group gap="sm">
          <Button
            loading={pending}
            disabled={!dirty || !valid}
            onClick={() => {
              onSave(plain(groups), () => {
                setJustSaved(true);
              });
            }}
          >
            Save
          </Button>
          <Button
            variant="default"
            disabled={(onCancel === undefined && !dirty) || pending}
            onClick={() => {
              if (onCancel !== undefined) onCancel();
              else edit(draft(saved));
            }}
          >
            Cancel
          </Button>
          {extra?.((l) => {
            edit(draft(l));
          })}
          {justSaved && !dirty && (
            <Group gap={4} c="teal">
              <IconCheck size="1rem" aria-hidden />
              <Text size="sm">Saved</Text>
            </Group>
          )}
        </Group>
      </Stack>

      <Box>
        <Preview groups={plain(groups).groups} />
      </Box>
    </SimpleGrid>
  );
}

/** How the sidebar will look. */
function Preview({ groups }: { groups: readonly SidebarHeader[] }) {
  return (
    <Paper
      withBorder
      p="sm"
      maw="18rem"
      component="figure"
      m={0}
      aria-label="Preview"
    >
      <Text size="xs" c="dimmed" mb="xs">
        Preview
      </Text>
      <Stack gap={6}>
        <Group gap="xs">
          <IconHome aria-hidden size="1rem" stroke={1.5} />
          <Text size="sm">Home</Text>
        </Group>
        {groups
          .filter((g) => g.items.length > 0)
          .map((g) => (
            <Stack key={g.title} gap={4}>
              <Text size="xs" fw={700} tt="uppercase" c="dimmed" mt="xs">
                {g.title}
              </Text>
              {g.items.map((page) => {
                const { label, icon: Icon } = SIDEBAR_PAGES[page];
                return (
                  <Group key={page} gap="xs">
                    <Icon aria-hidden size="1rem" stroke={1.5} />
                    <Text size="sm">{label}</Text>
                  </Group>
                );
              })}
            </Stack>
          ))}
      </Stack>
    </Paper>
  );
}
