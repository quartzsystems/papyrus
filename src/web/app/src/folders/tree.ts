// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Folders inside folders, for passwords and documents alike.

/** What the tree needs of a folder. */
export interface TreeFolder {
  id: string;
  name: string;
  parent_id: string | null;
}

/** Folder `id` and the folders above it, from the top level down; empty if unknown. */
export function folderPath<F extends TreeFolder>(folders: readonly F[], id: string): F[] {
  const byId = new Map(folders.map((f) => [f.id, f]));
  const path: F[] = [];
  const seen = new Set<string>();
  for (let f = byId.get(id); f !== undefined && !seen.has(f.id); f = byId.get(f.parent_id ?? "")) {
    seen.add(f.id);
    path.unshift(f);
  }
  return path;
}

/** Whether folder `id` is `ancestor` or inside it, at any depth. */
export function isWithin(folders: readonly TreeFolder[], id: string, ancestor: string): boolean {
  return folderPath(folders, id).some((f) => f.id === ancestor);
}

/** "2 Folders, 3 Documents": what a folder holds directly. */
export function holdsLabel(folders: number, items: number, noun: { one: string; many: string }) {
  const n = (count: number, one: string, many: string) =>
    `${String(count)} ${count === 1 ? one : many}`;
  const parts = folders > 0 ? [n(folders, "Folder", "Folders")] : [];
  return [...parts, n(items, noun.one, noun.many)].join(", ");
}
