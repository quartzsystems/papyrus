// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Badge,
  Button,
  Center,
  CheckIcon,
  ColorInput,
  ColorSwatch,
  FileButton,
  Group,
  Image,
  Loader,
  Paper,
  SegmentedControl,
  Stack,
  Switch,
  Text,
  TextInput,
  Title,
  Tooltip,
  UnstyledButton,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle, IconCheck, IconUpload } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import papyrusLogo from "../assets/papyrus-logo-on-dark.svg";
import {
  brandingSettingsQueryOptions,
  useSetBrandingLogo,
  useUpdateBranding,
  type BrandingSettings,
} from "../branding/queries";
import { PRODUCT_NAME } from "../components/usePageTitle";
import { LOGO_TYPES, prepareLogo } from "../organizations/logo";
import { ACCENTS, DEFAULT_ACCENT, type CornerRadius } from "../theme";

/** The largest side of the instance's logo, in pixels: sharp in the header. */
const INSTANCE_LOGO_SIZE = 512;

const RADII: { value: CornerRadius; label: string }[] = [
  { value: "none", label: "Square" },
  { value: "xs", label: "Slight" },
  { value: "sm", label: "Small" },
  { value: "md", label: "Medium" },
  { value: "lg", label: "Large" },
];

/** Settings / Branding: the logo, accent colour, corners and site address. */
export function BrandingTab() {
  const settings = useQuery(brandingSettingsQueryOptions);
  if (settings.isPending) {
    return (
      <Center py="xl" maw="40rem">
        <Loader size="sm" aria-label="Loading" />
      </Center>
    );
  }
  if (settings.isError) {
    return (
      <Alert
        color="red"
        variant="light"
        icon={<IconAlertCircle aria-hidden />}
        maw="40rem"
      >
        The settings could not be loaded. {settings.error.message}
      </Alert>
    );
  }
  return (
    <Stack gap="md" maw="40rem">
      <LogoSection saved={settings.data} />
      <LookForm saved={settings.data} />
    </Stack>
  );
}

/** The logo changes as soon as one is chosen, like a profile picture. */
function LogoSection({ saved }: { saved: BrandingSettings }) {
  const setLogo = useSetBrandingLogo();
  const [error, setError] = useState<string | null>(null);
  const take = (file: File | null) => {
    if (file === null) return;
    setError(null);
    prepareLogo(file, INSTANCE_LOGO_SIZE).then(
      (image) => {
        setLogo.mutate(image);
      },
      (e: unknown) => {
        setError(
          e instanceof Error ? e.message : "The image could not be read.",
        );
      },
    );
  };
  const problem = error ?? (setLogo.isError ? setLogo.error.message : null);
  return (
    <Paper withBorder p="md">
      <Stack gap="sm">
        <Title order={2} size="h4">
          Logo
        </Title>
        <Text size="sm" c="dimmed">
          Shown in the header and on the sign-in page in place of the{" "}
          {PRODUCT_NAME} logo. A wide logo on a transparent background looks
          best.
        </Text>
        <Paper bg="var(--mantine-color-body)" withBorder px="md" py="sm">
          <Image
            src={saved.logo_url ?? papyrusLogo}
            alt={saved.logo_url === null ? `${PRODUCT_NAME} logo` : "Your logo"}
            h="2rem"
            w="auto"
            fit="contain"
          />
        </Paper>
        {problem !== null && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {problem}
          </Alert>
        )}
        <Group gap="sm">
          <FileButton
            onChange={take}
            accept={LOGO_TYPES.join(",")}
            inputProps={{ "aria-label": "Logo file" }}
          >
            {(props) => (
              <Button
                variant="default"
                leftSection={<IconUpload size="1rem" aria-hidden />}
                loading={setLogo.isPending}
                {...props}
              >
                {saved.logo_url === null ? "Upload Logo" : "Replace Logo"}
              </Button>
            )}
          </FileButton>
          {saved.logo_url !== null && (
            <Button
              variant="subtle"
              color="red"
              disabled={setLogo.isPending}
              onClick={() => {
                setLogo.mutate(null);
              }}
            >
              Use the {PRODUCT_NAME} Logo
            </Button>
          )}
        </Group>
        <Text size="xs" c="dimmed">
          PNG, JPEG, WebP, GIF or SVG, up to 10 MB. It is stored as a PNG at
          most {INSTANCE_LOGO_SIZE} pixels on its longer side.
        </Text>
      </Stack>
    </Paper>
  );
}

interface LookValues {
  accent: string;
  radius: CornerRadius;
  site_url: string;
}

const valuesOf = (s: BrandingSettings): LookValues => ({
  accent: s.accent ?? DEFAULT_ACCENT,
  radius: s.radius,
  site_url: s.site_url ?? "",
});

const HEX = /^#[0-9a-f]{6}$/i;

function LookForm({ saved }: { saved: BrandingSettings }) {
  const update = useUpdateBranding();
  const [justSaved, setJustSaved] = useState(false);
  const form = useForm<LookValues>({
    mode: "controlled",
    initialValues: valuesOf(saved),
    validate: {
      accent: (v) => (HEX.test(v) ? null : "Enter a colour like #00d992."),
      site_url: (v) =>
        v.trim() === "" || /^https?:\/\/[^\s/?#]+/i.test(v.trim())
          ? null
          : "Enter an address starting with https://, such as https://papyrus.example.com.",
    },
    onValuesChange: () => {
      setJustSaved(false);
    },
  });
  const values = form.getValues();
  const accent = HEX.test(values.accent) ? values.accent : DEFAULT_ACCENT;

  const submit = form.onSubmit((v) => {
    update.mutate(
      {
        accent: v.accent.toLowerCase() === DEFAULT_ACCENT ? null : v.accent,
        radius: v.radius,
        site_url: v.site_url.trim() === "" ? null : v.site_url.trim(),
      },
      {
        onSuccess: (s) => {
          form.setInitialValues(valuesOf(s));
          form.setValues(valuesOf(s));
          setJustSaved(true);
        },
      },
    );
  });

  return (
    <form onSubmit={submit} noValidate>
      <Stack gap="md">
        {update.isError && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {update.error.message}
          </Alert>
        )}

        <Paper withBorder p="md">
          <Stack gap="sm">
            <Title order={2} size="h4">
              Theme
            </Title>
            <Text size="sm" c="dimmed">
              The accent colour of buttons, links, switches and selections, and
              how round corners are. Everyone sees it once it is saved.
            </Text>
            <Stack gap={6}>
              <Text size="sm" fw={500} id="accent-label">
                Accent Color
              </Text>
              <Group gap="xs" role="radiogroup" aria-labelledby="accent-label">
                {ACCENTS.map((a) => {
                  const chosen = values.accent.toLowerCase() === a.color;
                  return (
                    <Tooltip key={a.color} label={a.label} openDelay={300}>
                      <UnstyledButton
                        role="radio"
                        aria-checked={chosen}
                        aria-label={a.label}
                        onClick={() => {
                          form.setFieldValue("accent", a.color);
                        }}
                      >
                        <ColorSwatch
                          color={a.color}
                          size="1.75rem"
                          withShadow={false}
                        >
                          {chosen && (
                            <CheckIcon width="0.75rem" color="white" />
                          )}
                        </ColorSwatch>
                      </UnstyledButton>
                    </Tooltip>
                  );
                })}
              </Group>
            </Stack>
            <ColorInput
              label="Custom Color"
              description="Any colour of your own, such as your company's."
              format="hex"
              maw="16rem"
              swatches={ACCENTS.map((a) => a.color)}
              key={form.key("accent")}
              {...form.getInputProps("accent")}
            />
            <Stack gap={6}>
              <Text size="sm" fw={500} id="radius-label">
                Corners
              </Text>
              <SegmentedControl
                aria-labelledby="radius-label"
                data={RADII}
                maw="30rem"
                key={form.key("radius")}
                {...form.getInputProps("radius")}
              />
            </Stack>
            <Paper bg="var(--mantine-color-body)" withBorder p="md">
              <Stack gap="sm">
                <Text size="xs" c="dimmed">
                  Preview
                </Text>
                <Group gap="sm">
                  <Button
                    color={accent}
                    radius={values.radius === "none" ? 0 : values.radius}
                  >
                    Button
                  </Button>
                  <Button
                    variant="light"
                    color={accent}
                    radius={values.radius === "none" ? 0 : values.radius}
                  >
                    Light Button
                  </Button>
                  <Badge
                    color={accent}
                    radius={values.radius === "none" ? 0 : values.radius}
                  >
                    Active
                  </Badge>
                  <Switch
                    color={accent}
                    defaultChecked
                    label="On"
                    aria-label="Preview switch"
                  />
                  <Text size="sm" c={accent} td="underline">
                    A link
                  </Text>
                </Group>
              </Stack>
            </Paper>
          </Stack>
        </Paper>

        <Paper withBorder p="md">
          <Stack gap="sm">
            <Title order={2} size="h4">
              Site Address
            </Title>
            <TextInput
              label="Site URL"
              description="Where users reach Papyrus. Links in emails, such as password resets, lead here."
              placeholder="https://papyrus.example.com"
              key={form.key("site_url")}
              {...form.getInputProps("site_url")}
            />
            {values.site_url.trim() === "" && (
              <Group gap="xs">
                <Text size="sm" c="dimmed">
                  This page is at {window.location.origin}.
                </Text>
                <Button
                  variant="subtle"
                  size="compact-sm"
                  onClick={() => {
                    form.setFieldValue("site_url", window.location.origin);
                  }}
                >
                  Use This Address
                </Button>
              </Group>
            )}
          </Stack>
        </Paper>

        <Group gap="sm">
          <Button
            type="submit"
            loading={update.isPending}
            disabled={!form.isDirty()}
          >
            Save
          </Button>
          <Button
            variant="default"
            disabled={!form.isDirty() || update.isPending}
            onClick={() => {
              form.reset();
              update.reset();
            }}
          >
            Cancel
          </Button>
          {justSaved && (
            <Group gap={4} c="teal">
              <IconCheck size="1rem" aria-hidden />
              <Text size="sm">Saved</Text>
            </Group>
          )}
        </Group>
      </Stack>
    </form>
  );
}
