// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  FileButton,
  Group,
  Image,
  Loader,
  Modal,
  SimpleGrid,
  Stack,
  Text,
  UnstyledButton,
} from "@mantine/core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { IconAlertCircle, IconUpload } from "@tabler/icons-react";
import { useState } from "react";
import { queryKeys } from "../api/queryKeys";
import { attachmentsQueryOptions } from "../passwords/queries";
import { uploadPicture, type Attachment } from "./queries";

const PICTURE = /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i;

/** Add Media: a picture attached to the canvas already, or a new one. */
export function AddMediaModal({
  documentId,
  opened,
  onClose,
  onChoose,
}: {
  documentId: string;
  opened: boolean;
  onClose: () => void;
  onChoose: (picture: Attachment) => void;
}) {
  const queryClient = useQueryClient();
  const attachments = useQuery({
    ...attachmentsQueryOptions({ document: documentId }),
    enabled: opened,
  });
  const [uploading, setUploading] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const pictures = (attachments.data ?? []).filter(
    (a) => a.content_type.startsWith("image/") || PICTURE.test(a.name),
  );
  return (
    <Modal opened={opened} onClose={onClose} title="Add Media" size="lg">
      <Stack gap="md">
        {failed !== null && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {failed}
          </Alert>
        )}
        <Group>
          <FileButton
            accept="image/*"
            onChange={(file) => {
              if (file === null) return;
              setUploading(true);
              setFailed(null);
              uploadPicture(documentId, file).then(
                (a) => {
                  setUploading(false);
                  void queryClient.invalidateQueries({
                    queryKey: queryKeys.passwordAttachments,
                  });
                  onChoose(a);
                },
                (e: unknown) => {
                  setUploading(false);
                  setFailed(
                    `The picture could not be uploaded. ${e instanceof Error ? e.message : ""}`,
                  );
                },
              );
            }}
          >
            {(props) => (
              <Button
                {...props}
                loading={uploading}
                leftSection={<IconUpload aria-hidden size="1rem" />}
              >
                Upload Picture
              </Button>
            )}
          </FileButton>
        </Group>
        {attachments.isPending && (
          <Loader size="sm" aria-label="Loading pictures" />
        )}
        {attachments.data !== undefined && pictures.length === 0 && (
          <Text size="sm" c="dimmed">
            No pictures are attached to this canvas yet.
          </Text>
        )}
        {pictures.length > 0 && (
          <>
            <Text size="sm" c="dimmed">
              Or choose one attached already:
            </Text>
            <SimpleGrid cols={{ base: 2, sm: 3 }} spacing="sm">
              {pictures.map((a) => (
                <UnstyledButton
                  key={a.id}
                  aria-label={a.name}
                  onClick={() => {
                    onChoose(a);
                  }}
                >
                  <Stack gap={4}>
                    <Image
                      src={a.download_url}
                      alt=""
                      h="6rem"
                      fit="contain"
                      radius="sm"
                    />
                    <Text size="xs" truncate>
                      {a.name}
                    </Text>
                  </Stack>
                </UnstyledButton>
              ))}
            </SimpleGrid>
          </>
        )}
      </Stack>
    </Modal>
  );
}
