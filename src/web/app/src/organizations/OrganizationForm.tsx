// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Group,
  Select,
  SimpleGrid,
  Stack,
  Text,
  TextInput,
  Textarea,
  Title,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { useState } from "react";
import { queryKeys } from "../api/queryKeys";
import { useCan } from "../auth/guards";
import { LabelSelect } from "./LabelSelect";
import { LogoInput, type LogoChange } from "./LogoInput";
import { countryOptions, regionOptions } from "./places";
import {
  saveLogo,
  useCreateOrganization,
  useUpdateOrganization,
  type Label,
  type Location,
  type OrganizationDetail,
} from "./queries";

interface Props {
  /** The organization to edit, or `null` to create one. */
  organization: OrganizationDetail | null;
  types: readonly Label[];
  statuses: readonly Label[];
  /** After saving or cancelling. */
  onDone: () => void;
}

const MAX_DESCRIPTION = 2000;

interface FormValues {
  name: string;
  type_id: string | null;
  status_id: string | null;
  description: string;
  location_name: string;
  address_1: string;
  address_2: string;
  city: string;
  country: string | null;
  region: string;
  postal_code: string;
}

/** The labels offered, plus the organization's own if it has since been archived. */
function withCurrent(labels: readonly Label[], current: Label | null | undefined): readonly Label[] {
  return current == null || labels.some((l) => l.id === current.id) ? labels : [...labels, current];
}

/** New organization, or edit one: name, type, status, description, logo and primary location. */
export function OrganizationForm({ organization, types, statuses, onDone }: Props) {
  const isNew = organization === null;
  const canAddLabels = useCan("organizations.create");
  // Setting a logo is an edit, so it needs that permission even on a new organization.
  const canSetLogo = useCan("organizations.edit");
  const create = useCreateOrganization();
  const update = useUpdateOrganization();
  const queryClient = useQueryClient();
  const [logo, setLogo] = useState<LogoChange>({ kind: "keep" });
  // Set once a new organization exists, so that trying again after a failed
  // logo upload saves it rather than creating it twice.
  const [created, setCreated] = useState<OrganizationDetail | null>(null);
  const location = organization?.primary_location ?? null;

  const form = useForm<FormValues>({
    mode: "controlled",
    initialValues: {
      name: organization?.name ?? "",
      type_id: organization?.type?.id ?? null,
      status_id: organization?.status?.id ?? null,
      description: organization?.description ?? "",
      location_name: location?.name ?? "",
      address_1: location?.address_1 ?? "",
      address_2: location?.address_2 ?? "",
      city: location?.city ?? "",
      country: location?.country ?? null,
      region: location?.region ?? "",
      postal_code: location?.postal_code ?? "",
    },
    validate: {
      name: (v) => (v.trim() === "" ? "Enter a name." : null),
      description: (v) =>
        v.length > MAX_DESCRIPTION ? `Use at most ${String(MAX_DESCRIPTION)} characters.` : null,
      // A location needs a name and an address; on an existing organization
      // without one, the location may stay empty.
      location_name: (v, all) =>
        v.trim() === "" && (isNew || location !== null || all.address_1.trim() !== "")
          ? "Enter a location name."
          : null,
      address_1: (v, all) =>
        v.trim() === "" && (isNew || location !== null || all.location_name.trim() !== "")
          ? "Enter an address."
          : null,
    },
  });

  const save = useMutation({
    mutationFn: async (v: FormValues) => {
      const primary: Location | undefined =
        v.location_name.trim() === "" && v.address_1.trim() === ""
          ? undefined
          : {
              name: v.location_name.trim(),
              address_1: v.address_1.trim(),
              address_2: v.address_2.trim(),
              city: v.city.trim(),
              region: v.region.trim(),
              postal_code: v.postal_code.trim(),
              country: v.country,
            };
      const fields = {
        name: v.name.trim(),
        type_id: v.type_id,
        status_id: v.status_id,
        description: v.description.trim(),
        primary_location: primary,
      };
      const existing = organization ?? created;
      let saved: OrganizationDetail;
      if (existing === null) {
        saved = await create.mutateAsync(fields);
        setCreated(saved);
      } else {
        saved = await update.mutateAsync({ id: existing.id, body: fields });
      }
      if (logo.kind !== "keep") {
        await saveLogo(saved.id, logo.kind === "set" ? logo.image : null);
        await queryClient.invalidateQueries({ queryKey: queryKeys.organizations });
      }
    },
    onSuccess: onDone,
  });

  const values = form.getValues();
  const regions = regionOptions(values.country);

  return (
    <form
      onSubmit={form.onSubmit((v) => {
        save.mutate(v);
      })}
      noValidate
    >
      <Stack gap="md" maw="40rem">
        {save.error !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {save.error.message}
          </Alert>
        )}
        <TextInput label="Name" withAsterisk key={form.key("name")} {...form.getInputProps("name")} />
        <SimpleGrid cols={{ base: 1, xs: 2 }}>
          <LabelSelect
            kind="type"
            label="Type"
            labels={withCurrent(types, organization?.type)}
            value={values.type_id}
            onChange={(id) => {
              form.setFieldValue("type_id", id);
            }}
            canCreate={canAddLabels}
          />
          <LabelSelect
            kind="status"
            label="Status"
            labels={withCurrent(statuses, organization?.status)}
            value={values.status_id}
            onChange={(id) => {
              form.setFieldValue("status_id", id);
            }}
            canCreate={canAddLabels}
          />
        </SimpleGrid>

        <Stack gap="xs" mt="sm">
          <Title order={2} size="h4">
            Primary Location
          </Title>
          <Text size="sm" c="dimmed">
            The organization&apos;s main site. It becomes one of its locations.
          </Text>
        </Stack>
        <TextInput
          label="Location Name"
          withAsterisk={isNew || location !== null}
          key={form.key("location_name")}
          {...form.getInputProps("location_name")}
        />
        <TextInput
          label="Address"
          withAsterisk={isNew || location !== null}
          key={form.key("address_1")}
          {...form.getInputProps("address_1")}
        />
        <TextInput
          label="Address Line 2"
          key={form.key("address_2")}
          {...form.getInputProps("address_2")}
        />
        <TextInput label="City" key={form.key("city")} {...form.getInputProps("city")} />
        <SimpleGrid cols={{ base: 1, xs: 2 }}>
          <Select
            label="Country"
            placeholder="Choose"
            data={countryOptions()}
            searchable
            clearable
            key={form.key("country")}
            {...form.getInputProps("country")}
            onChange={(country: string | null) => {
              form.setFieldValue("country", country);
              form.setFieldValue("region", "");
            }}
          />
          {regions === null ? (
            <TextInput
              label="State/Province"
              key={form.key("region")}
              {...form.getInputProps("region")}
            />
          ) : (
            <Select
              label="State/Province"
              placeholder="Choose"
              data={regions}
              searchable
              clearable
              value={values.region === "" ? null : values.region}
              onChange={(region) => {
                form.setFieldValue("region", region ?? "");
              }}
            />
          )}
        </SimpleGrid>
        <TextInput
          label="Zip/Postal Code"
          maw="15rem"
          key={form.key("postal_code")}
          {...form.getInputProps("postal_code")}
        />

        <Stack gap="xs" mt="sm">
          <Title order={2} size="h4">
            Details
          </Title>
        </Stack>
        {canSetLogo && (
          <LogoInput
            name={values.name}
            currentUrl={organization?.logo_url ?? null}
            value={logo}
            onChange={setLogo}
          />
        )}
        <Textarea
          label="Description"
          autosize
          minRows={3}
          maxRows={10}
          key={form.key("description")}
          {...form.getInputProps("description")}
        />

        <Group justify="flex-end" mt="sm">
          <Button variant="default" onClick={onDone}>
            Cancel
          </Button>
          <Button type="submit" loading={save.isPending}>
            {isNew ? "Create Organization" : "Save"}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
