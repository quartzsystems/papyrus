// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The whole theme: Mantine's defaults, used in the dark color scheme only (see
// main.tsx), with the Quartz green as the primary color.

import {
  ActionIcon,
  createTheme,
  rem,
  Tooltip,
  type MantineColorsTuple,
} from "@mantine/core";

// Built around the three greens of the supplied Papyrus logo: #00d992 (5),
// #009466 (7) and #00543a (9).
const quartz: MantineColorsTuple = [
  "#e5fff5",
  "#ccfbe9",
  "#9af5d3",
  "#63efbb",
  "#36e9a6",
  "#00d992",
  "#00b47a",
  "#009466",
  "#00754f",
  "#00543a",
];

export const theme = createTheme({
  components: {
    // Red subtle icon buttons, such as a table's Delete, light up on hover in
    // the same solid red as a Delete button (red.8), with a white icon.
    ActionIcon: ActionIcon.extend({
      vars: (_theme, props) =>
        props.variant === "subtle" && props.color === "red"
          ? {
              root: {
                "--ai-hover": "var(--mantine-color-red-8)",
                "--ai-hover-color": "var(--mantine-color-white)",
              },
            }
          : { root: {} },
    }),
    // Dark like the menus rather than Mantine's white, set off by a border.
    Tooltip: Tooltip.extend({
      vars: () => ({
        tooltip: {
          "--tooltip-bg": "var(--mantine-color-dark-6)",
          "--tooltip-color": "var(--mantine-color-text)",
        },
      }),
      styles: {
        tooltip: {
          border: `${rem(1)} solid var(--mantine-color-dark-4)`,
          boxShadow: "var(--mantine-shadow-md)",
        },
      },
    }),
  },
  colors: { quartz },
  primaryColor: "quartz",
  // The logo's bright green, with dark text on it. One shade for both schemes:
  // Mantine picks the text color from the light one.
  primaryShade: 5,
  autoContrast: true,
  // Nearly square corners everywhere: 2px.
  defaultRadius: "xs",
  // Mantine's shadows are tuned for light backgrounds and vanish on dark ones.
  shadows: {
    xs: `0 ${rem(1)} ${rem(2)} rgba(0, 0, 0, 0.3)`,
    sm: `0 ${rem(1)} ${rem(3)} rgba(0, 0, 0, 0.35), 0 ${rem(1)} ${rem(2)} rgba(0, 0, 0, 0.25)`,
    md: `0 ${rem(4)} ${rem(6)} rgba(0, 0, 0, 0.3), 0 ${rem(2)} ${rem(4)} rgba(0, 0, 0, 0.25)`,
    lg: `0 ${rem(8)} ${rem(16)} rgba(0, 0, 0, 0.3), 0 ${rem(3)} ${rem(6)} rgba(0, 0, 0, 0.25)`,
    xl: `0 ${rem(12)} ${rem(24)} rgba(0, 0, 0, 0.35), 0 ${rem(4)} ${rem(8)} rgba(0, 0, 0, 0.25)`,
  },
});

/** The only color scheme. There is no toggle. */
export const COLOR_SCHEME = "dark";
