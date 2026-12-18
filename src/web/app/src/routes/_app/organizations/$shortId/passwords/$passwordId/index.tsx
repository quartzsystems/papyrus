// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Anchor, Center, Loader, Stack } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { ApiProblem } from "../../../../../../api/problem";
import { useCan } from "../../../../../../auth/guards";
import { usePageTitle } from "../../../../../../components/usePageTitle";
import { PasswordPage } from "../../../../../../passwords/PasswordPage";
import {
  revisionQueryOptions,
  useRestoreRevision,
  type PasswordDetail,
} from "../../../../../../passwords/queries";
import { useCurrentPassword } from "./route";

interface PasswordSearch {
  /** A saved version's nine-digit id, to show that version instead of the live one. */
  version_id?: number;
}

export const Route = createFileRoute("/_app/organizations/$shortId/passwords/$passwordId/")({
  validateSearch: (search: Record<string, unknown>): PasswordSearch => {
    const v = Number(search.version_id);
    return Number.isInteger(v) && v >= 100_000_000 && v <= 999_999_999 ? { version_id: v } : {};
  },
  component: ShowPassword,
});

const LONG_DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "long", timeStyle: "short" });

function ShowPassword() {
  const { shortId } = Route.useParams();
  const { version_id: version } = Route.useSearch();
  const password = useCurrentPassword().data;
  usePageTitle(password?.name ?? "Password");
  if (password === undefined) return null;
  return version === undefined ? (
    <PasswordPage organization={shortId} password={password} />
  ) : (
    <PasswordVersion organization={shortId} live={password} version={version} />
  );
}

/** The password as a saved version kept it, with a way back to live. */
function PasswordVersion({
  organization,
  live,
  version,
}: {
  organization: string;
  live: PasswordDetail;
  version: number;
}) {
  const navigate = useNavigate();
  const revision = useQuery(revisionQueryOptions(live.id, version));
  const restore = useRestoreRevision();
  const canEdit = useCan("documentation.edit");
  const toLive = () => {
    void navigate({
      to: "/organizations/$shortId/passwords/$passwordId",
      params: { shortId: organization, passwordId: String(live.short_id) },
      search: {},
    });
  };

  if (revision.error !== null) {
    const missing = revision.error instanceof ApiProblem && revision.error.status === 404;
    return (
      <Alert
        color={missing ? "yellow" : "red"}
        variant="light"
        icon={<IconAlertCircle aria-hidden />}
        maw="40rem"
      >
        {missing
          ? "This password has no such version."
          : `The version could not be loaded. ${revision.error.message}`}
      </Alert>
    );
  }
  if (revision.data === undefined) {
    return (
      <Center py="xl">
        <Loader size="sm" aria-label="Loading version" />
      </Center>
    );
  }
  const { revision: r, password } = revision.data;
  if (r.live) return <PasswordPage organization={organization} password={live} />;
  return (
    <Stack gap="lg">
      <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />}>
        You are viewing the Password version from {LONG_DATE.format(new Date(r.created_at))}.{" "}
        {canEdit && live.archived_at === null && (
          <Anchor
            component="button"
            type="button"
            fw={600}
            inherit
            disabled={restore.isPending}
            onClick={() => {
              restore.mutate({ id: live.id, version }, { onSuccess: toLive });
            }}
          >
            Replace live version with this version now.
          </Anchor>
        )}
      </Alert>
      {restore.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          {restore.error.message}
        </Alert>
      )}
      <PasswordPage organization={organization} password={password} version={version} />
    </Stack>
  );
}
