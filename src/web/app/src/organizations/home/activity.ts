// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

/**
 * What an audit action says someone did, to go between their name and the
 * item's: "created the Password", "updated the Quick Notes". `noun` is the
 * kind of item named after it, if one is.
 */
export interface ActionWords {
  verb: string;
  noun?: string;
}

const VERBS: Record<string, string> = {
  create: "created",
  update: "updated",
  archive: "archived",
  restore: "restored",
  restore_version: "restored an earlier version of",
};

const NOUNS: Record<string, string> = {
  password: "the Password",
  document: "the Document",
};

/** The words for an audit action, or the action itself for one not known here. */
export function actionWords(action: string): ActionWords {
  switch (action) {
    case "organization.create":
      return { verb: "created the organization" };
    case "organization.update":
      return { verb: "updated the organization's details" };
    case "organization.quick_notes_update":
      return { verb: "updated the Quick Notes" };
  }
  const [resource = "", verb = ""] = action.split(".", 2);
  const v = VERBS[verb];
  const n = NOUNS[resource];
  return v === undefined || n === undefined ? { verb: action } : { verb: v, noun: n };
}
