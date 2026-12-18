// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Placeholder only. It proves the build, embed, dev-proxy and generated-client
// pipeline. The real UI is designed and built in a later milestone.

import { useEffect, useState } from "react";
import { api, type Schemas } from "./api/client";

type HealthState =
  | { kind: "loading" }
  | { kind: "ok"; health: Schemas["Health"] }
  | { kind: "error"; message: string };

export function App() {
  const [state, setState] = useState<HealthState>({ kind: "loading" });

  useEffect(() => {
    let cancelled = false;
    api
      .GET("/api/v1/health")
      .then(({ data, response }) => {
        if (cancelled) return;
        if (data === undefined) {
          setState({ kind: "error", message: `HTTP ${String(response.status)}` });
        } else {
          setState({ kind: "ok", health: data });
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) setState({ kind: "error", message: String(err) });
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <main>
      <h1>Papyrus</h1>
      {state.kind === "loading" && <p>API status: checking…</p>}
      {state.kind === "ok" && (
        <p>
          API status: {state.health.status} (version {state.health.version}, build{" "}
          {state.health.build_id})
        </p>
      )}
      {state.kind === "error" && <p>API status: unavailable ({state.message})</p>}
    </main>
  );
}
