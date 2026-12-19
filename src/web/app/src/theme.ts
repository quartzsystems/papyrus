// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The whole theme: Mantine's defaults, used in the dark color scheme only (see
// main.tsx), with the Quartz green as the primary color.

import {
  ActionIcon,
  Button,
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

// Variants that sit on the page rather than fill with their color.
const UNFILLED = new Set(["default", "subtle", "transparent", "outline", "light"]);
const NEUTRAL = new Set(["default", "subtle", "transparent"]);

/** The hover of a button of this variant and color, or Mantine's own. */
function hoverFor(
  variant: string | undefined,
  color: string | undefined,
): { bg: string; color: string } | null {
  const v = variant ?? "filled";
  if (color?.startsWith("red") && UNFILLED.has(v)) {
    return { bg: "var(--mantine-color-red-8)", color: "var(--mantine-color-white)" };
  }
  if (NEUTRAL.has(v) && (color === undefined || color === "gray" || color === "dark")) {
    return { bg: "var(--mantine-color-dark-4)", color: "var(--mantine-color-white)" };
  }
  return null;
}

export const theme = createTheme({
  components: {
    // One hover for every button that is not the green one: neutral buttons
    // light up gray, and red ones, such as Delete or Archive, fill with the
    // solid red of a confirming Delete button (red.8), with white on it.
    ActionIcon: ActionIcon.extend({
      vars: (_theme, props) => {
        const hover = hoverFor(props.variant, props.color);
        return {
          root: hover ? { "--ai-hover": hover.bg, "--ai-hover-color": hover.color } : {},
        };
      },
    }),
    Button: Button.extend({
      vars: (_theme, props) => {
        const hover = hoverFor(props.variant, props.color);
        return {
          root: hover ? { "--button-hover": hover.bg, "--button-hover-color": hover.color } : {},
        };
      },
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
