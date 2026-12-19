// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

/** Every TanStack Query key, in one place. */
export const queryKeys = {
  session: ["session"],
  /** The signed-in user's own sessions, for their list. */
  mySessions: ["my-sessions"],
  passwordPolicy: ["password-policy"],
  securitySettings: ["settings", "security"],
  /** The instance's look, for everyone; brandingSettings adds the site URL. */
  branding: ["branding"],
  brandingSettings: ["settings", "branding"],
  emailSettings: ["settings", "email"],
  /** The default organization sidebar; organizations' own are under organizationSidebars. */
  defaultSidebar: ["settings", "organization-sidebar"],
  users: ["users"],
  roles: ["roles"],
  groups: ["groups"],
  /** Every organization the user can access, for pickers; also the prefix of the keys below. */
  organizations: ["organizations"],
  organizationPages: ["organizations", "page"],
  organizationShortcuts: ["organizations", "shortcuts"],
  organizationDetails: ["organizations", "detail"],
  /** The sidebar an organization shows, by organization short id. */
  organizationSidebars: ["organizations", "sidebar"],
  /** An organization's home page and its activity feed, by organization short id. */
  organizationHome: ["organizations", "home"],
  organizationActivity: ["organizations", "activity"],
  organizationTypes: ["organization-types"],
  organizationStatuses: ["organization-statuses"],
  /** An organization's passwords and folders, by organization short id; also the prefix of the next. */
  passwords: ["passwords"],
  passwordLists: ["passwords", "list"],
  passwordDetails: ["passwords", "detail"],
  /** A password's saved versions, one version, its attachments and its related items. */
  passwordRevisions: ["passwords", "revisions"],
  passwordRevision: ["passwords", "revision"],
  passwordAttachments: ["passwords", "attachments"],
  passwordRelated: ["passwords", "related"],
  /** An organization's documents and folders, by organization short id. */
  documents: ["documents"],
  documentLists: ["documents", "list"],
  documentDetails: ["documents", "detail"],
  /** A written document's text and draft, revisions, access and passwords, by document id. */
  documentContent: ["documents", "content"],
  documentRevisions: ["documents", "revisions"],
  documentAccess: ["documents", "access"],
  documentPasswords: ["documents", "passwords"],
  /** What a canvas holds, by document id. */
  canvases: ["documents", "canvas"],
  /** A file document's contents, by document id: apart, so changes to documents do not fetch them again. */
  documentFiles: ["document-files"],
  /** The Admin list of document statuses, with counts. */
  documentStatuses: ["document-statuses"],
  /** Admin's Activity Logs: a page of them by filter, and the kinds of action. */
  activityLog: ["activity-log"],
  activityLogCategories: ["activity-log", "categories"],
  /** The Admin list of password categories, with counts. */
  passwordCategories: ["password-categories"],
} as const;
