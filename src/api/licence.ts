import { call } from "../api";
import pkg from "../../package.json";

// The version of these screens: a till must run the same as the server (see LicenceBanner).
export const SCREENS_VERSION: string = pkg.version;
export const LICENCE_CHANGED = "licence-changed";

export type LicenceState = "ok" | "reminder" | "urgent" | "grace" | "expired" | "trial";

export interface LicenceSummary {
  mode: "licence" | "trial";
  state: LicenceState;
  blocked: boolean;
  expiry: string;
  days_left: number;
  grace_end: string | null;
  clock_warning: boolean;
  vendor_contact: string;
  client: string | null;
  shop: string | null;
}

export interface ServerInfo {
  version: string;
  schema: number;
  licence: LicenceSummary;
}

export interface Licence {
  id: number;
  client: string;
  shop: string;
  edition: string;
  start: string;
  expiry: string;
  issued: string;
  max_posts: number | null;
  max_stores: number | null;
}

export interface LicenceStatus extends Omit<LicenceSummary, "client" | "shop"> {
  today: string;
  licence: Licence | null;
  posts_used: number;
  stores_used: number;
}

export interface LicenceEntry {
  licence_id: number;
  client: string;
  shop: string;
  edition: string;
  start: string;
  expiry: string;
  max_posts: number | null;
  max_stores: number | null;
  entered: string;
  entered_by: string | null;
}

export const licenceApi = {
  serverInfo: () => call<ServerInfo>("server_info"),
  get: () => call<{ status: LicenceStatus; history: LicenceEntry[] }>("licence_get"),
  enter: (key: string) => call<LicenceStatus>("licence_enter", { key }),
  saveVendor: (contact: string) => call<null>("licence_vendor_save", { contact }),
};

// 2026-12-31 -> 31/12/2026
export const dmy = (iso: string | null | undefined) => (iso ? iso.slice(0, 10).split("-").reverse().join("/") : "");
