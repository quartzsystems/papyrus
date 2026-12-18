// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Box } from "@mantine/core";
import { useMemo } from "react";
import { encode } from "uqr";

interface Props {
  /** What the code holds, such as an otpauth:// URI. */
  value: string;
  /** What a screen reader says instead of the picture. */
  label: string;
  /** Width and height. */
  size?: string;
}

/**
 * A QR code drawn here as SVG, dark on light whatever the color scheme, with
 * the quiet zone scanners need. Nothing is fetched to draw it.
 */
export function QrCode({ value, label, size = "12rem" }: Props) {
  const { path, extent } = useMemo(() => {
    const qr = encode(value, { ecc: "M", border: 2 });
    const parts: string[] = [];
    qr.data.forEach((row, y) => {
      row.forEach((dark, x) => {
        if (dark) parts.push(`M${String(x)} ${String(y)}h1v1h-1z`);
      });
    });
    return { path: parts.join(""), extent: qr.size };
  }, [value]);

  return (
    <Box bg="white" c="black" w={size} h={size} bdrs="sm">
      <svg
        role="img"
        aria-label={label}
        viewBox={`0 0 ${String(extent)} ${String(extent)}`}
        width="100%"
        height="100%"
        shapeRendering="crispEdges"
      >
        <path d={path} fill="currentColor" />
      </svg>
    </Box>
  );
}
