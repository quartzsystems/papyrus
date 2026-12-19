// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

/**
 * What an audit action says someone did, to go between their name and the
 * item's: "created the Password", "signed in". `noun` is the kind of item
 * named after it, if one is.
 */
export interface ActionWords {
  verb: string;
  noun?: string;
}

/** Actions said in words of their own. */
const WHOLE: Record<string, ActionWords> = {
  "auth.login": { verb: "signed in" },
  "auth.login_failed": { verb: "failed to sign in" },
  "auth.logout": { verb: "signed out" },
  "auth.mfa_challenge": { verb: "was asked for a second factor" },
  "auth.mfa_failed": { verb: "entered a wrong second-factor code" },
  "auth.session_revoked": { verb: "ended a session" },
  "mfa.totp_enroll_started": { verb: "started setting up an authenticator app" },
  "mfa.totp_enabled": { verb: "turned on an authenticator app" },
  "mfa.totp_disabled": { verb: "turned off their authenticator app" },
  "mfa.recovery_codes_regenerated": { verb: "made new recovery codes" },
  "mfa.recovery_code_used": { verb: "signed in with a recovery code" },
  "mfa.reset": { verb: "reset the second factor of", noun: "the user" },
  "user.password_reset": { verb: "reset the sign-in password of", noun: "the user" },
  "user.password_changed": { verb: "changed their sign-in password" },
  "user.avatar_set": { verb: "changed their picture" },
  "user.avatar_remove": { verb: "removed their picture" },
  "settings.update": { verb: "changed the settings" },
  "organization.create": { verb: "created the organization" },
  "organization.update": { verb: "updated the organization's details" },
  "organization.archive": { verb: "archived the organization" },
  "organization.favorite": { verb: "added the organization to their favorites" },
  "organization.unfavorite": { verb: "removed the organization from their favorites" },
  "organization.logo_set": { verb: "changed the organization's logo" },
  "organization.logo_remove": { verb: "removed the organization's logo" },
  "organization.quick_notes_update": { verb: "updated the Quick Notes" },
  "password.reveal": { verb: "revealed", noun: "the Password" },
  "password.reveal_throttled": { verb: "was slowed down revealing", noun: "the Password" },
  "password.otp": { verb: "showed the one-time code of", noun: "the Password" },
  "document.draft_save": { verb: "saved a draft of", noun: "the Document" },
  "document.draft_discard": { verb: "discarded the draft of", noun: "the Document" },
  "document.publish": { verb: "published", noun: "the Document" },
  "document.revision_restore": {
    verb: "restored an earlier revision of",
    noun: "the Document",
  },
  "document.password_embed": { verb: "added a password to", noun: "the Document" },
  "document.password_remove": { verb: "removed a password from", noun: "the Document" },
  "attachment.create": { verb: "attached a file" },
  "attachment.download": { verb: "downloaded an attachment" },
  "attachment.delete": { verb: "deleted an attachment" },
  "related_item.add": { verb: "related two items" },
  "related_item.remove": { verb: "removed a related item" },
  "data.import": { verb: "imported data" },
};

const VERBS: Record<string, string> = {
  create: "created",
  update: "updated",
  delete: "deleted",
  archive: "archived",
  restore: "restored",
  restore_version: "restored an earlier version of",
};

const NOUNS: Record<string, string> = {
  password: "the Password",
  document: "the Document",
  user: "the user",
  role: "the role",
  group: "the group",
  password_folder: "the password folder",
  document_folder: "the document folder",
  password_category: "the password category",
  document_status: "the document status",
};

/** The words for an audit action, or the action itself for one not known here. */
export function actionWords(action: string): ActionWords {
  const whole = WHOLE[action];
  if (whole !== undefined) return whole;
  const [resource = "", verb = ""] = action.split(".", 2);
  const v = VERBS[verb];
  const n = NOUNS[resource];
  return v === undefined || n === undefined ? { verb: action } : { verb: v, noun: n };
}

/** What a kind of action is called in a filter: the part before the dot. */
export function categoryLabel(category: string): string {
  const labels: Record<string, string> = {
    auth: "Signing in",
    mfa: "Second factor",
    user: "Users",
    role: "Roles",
    group: "Groups",
    settings: "Settings",
    organization: "Organizations",
    password: "Passwords",
    password_folder: "Password folders",
    password_category: "Password categories",
    document: "Documents",
    document_folder: "Document folders",
    document_status: "Document statuses",
    attachment: "Attachments",
    related_item: "Related items",
    data: "Data",
  };
  return labels[category] ?? category;
}
