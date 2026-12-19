// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { keepPreviousData, queryOptions } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type LogEntry = Schemas["LogEntryView"];
export type LogPage = Schemas["LogPage"];

/** Which entries of the log to show, and which page of them. */
export interface LogFilter {
  user_id?: string;
  organization_id?: string;
  category?: string;
  page: number;
  per_page: number;
}

/** A page of the activity log, newest first. */
export const activityLogQueryOptions = (filter: LogFilter) =>
  queryOptions({
    queryKey: [...queryKeys.activityLog, "page", filter],
    queryFn: async (): Promise<LogPage> => {
      const { data, error, response } = await api.GET("/api/v1/admin/activity-log", {
        params: { query: filter },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    placeholderData: keepPreviousData,
  });

/** The kinds of action in the log, such as `auth` and `password`. */
export const activityLogCategoriesQueryOptions = queryOptions({
  queryKey: queryKeys.activityLogCategories,
  queryFn: async (): Promise<string[]> => {
    const { data, error, response } = await api.GET("/api/v1/admin/activity-log/categories");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});
