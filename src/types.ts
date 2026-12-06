// SPDX-License-Identifier: Apache-2.0
// The shapes the Rust side sends (src-tauri/src/hub.rs and jobs.rs).

export type Fetch = { kind: "notYet" } | { kind: "fresh" } | { kind: "offline" } | { kind: "off" } | { kind: "refused"; message: string };

export interface View {
  hubVersion: string;
  catalogDate: string | null;
  fetch: Fetch;
  lastCheck: number | null;
  keyMissing: boolean;
  needsNewerHub: boolean;
  hubUpdate: { version: string; size: number } | null;
  justUpdated: string | null;
  apps: AppView[];
  /** The add-ons that suit this computer (the GPU Voice Pack, only where its graphics are found), in a section of their own. */
  addOns: AppView[];
  web: { id: string; name: string; description: string; url: string }[];
  comingSoon: { id: string; name: string; description: string; mark?: { letters: string; color: string; icon?: string | null } | null }[];
  updatesReady: number;
  settings: { offerPreviews: boolean; keepInTray: boolean; dailyCheck: boolean; askedStartWithWindows: boolean };
  startWithWindows: boolean;
  policy: { checks: boolean; startWithWindows: boolean; previews: boolean };
  jobs: string[];
  /** Update all or Install all while it runs. */
  batch: Batch | null;
  repository: string;
  /** Which computer the hub runs on: each has its own words (Start with Windows or Open at login, the tray or the menu bar). */
  os: "windows" | "mac";
}

export interface Batch {
  kind: "update" | "install";
  total: number;
  done: number;
  /** The name of the app (or the hub) being done now. */
  current: string | null;
  /** The ids of the apps still waiting their turn. */
  queued: string[];
  notDone: string[];
  hubLast: boolean;
}

export interface AppView {
  id: string;
  name: string;
  letters: string;
  color: string;
  /** The app's own icon (a data: address from the signed catalog), shown in place of the round mark when there is one. */
  icon?: string | null;
  description: string;
  installed: { version: string; exact: boolean; folderKnown: boolean } | null;
  offer: { version: string; preview: boolean; size: number } | null;
  update: boolean;
  running: boolean;
  needsNewerHub: boolean;
  previewBlocked: boolean;
  extras: { index: number; name: string; description: string; size: number }[];
  /** An add-on: it has nothing to open, and its description is shown under its name. */
  addOn: boolean;
}

export interface JobEvent {
  id: string;
  stage: "downloading" | "checking" | "waiting" | "installing" | "removing" | "done" | "failed" | "cancelled";
  received: number;
  total: number;
  message: string;
}
