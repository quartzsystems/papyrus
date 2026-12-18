// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useDocumentTitle } from "@mantine/hooks";

export const PRODUCT_NAME = "Papyrus";

/** Sets `document.title` to "<title> · Papyrus". */
export function usePageTitle(title: string): void {
  useDocumentTitle(`${title} · ${PRODUCT_NAME}`);
}
