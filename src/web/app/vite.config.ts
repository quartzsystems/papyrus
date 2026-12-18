// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { tanstackRouter } from "@tanstack/router-plugin/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// The generated route tree carries the license header like every other source file.
const LICENSE_HEADER = [
  "// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is",
  "// licensed under the terms of the MIT license which can be found in the",
  "// root directory of this project.",
].join("\n");

export default defineConfig({
  plugins: [
    // Must come before the React plugin.
    tanstackRouter({
      target: "react",
      autoCodeSplitting: true,
      routeFileIgnorePattern: "\\.test\\.",
      routeTreeFileHeader: [
        LICENSE_HEADER,
        "/* eslint-disable */",
        "// @ts-nocheck",
        "// noinspection JSUnusedGlobalSymbols",
      ],
    }),
    react(),
  ],
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
    // The API runs on :8080 during development (`just dev`).
    proxy: {
      "/api": { target: "http://127.0.0.1:8080" },
    },
  },
  build: {
    outDir: "dist",
    assetsDir: "assets",
    emptyOutDir: true,
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    css: true,
  },
});
