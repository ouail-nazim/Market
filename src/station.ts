import { invoke } from "@tauri-apps/api/core";

// Desktop app only: what this PC is in the shop (config.json in the app data folder, see README.md).
export const inTauri = "__TAURI_INTERNALS__" in window;

export type StationRole = "server" | "client";
export type StationKind = "till" | "office";

export interface StationInfo {
  config: {
    role: StationRole | null;
    server: string | null;
    kind: StationKind | null;
    http_port: number;
    https: boolean;
    https_port: number;
    device_id: string;
  };
  status: { running: boolean; http_urls: string[]; https_urls: string[]; error: string | null; warnings: string[] };
  hostname: string;
  lan_ips: string[];
  version: string;
}

export interface FoundServer {
  address: string;
  name: string;
}

export const station = {
  get: () => invoke<StationInfo>("station_get"),
  set: (choice: { role: StationRole; server?: string; kind?: StationKind }) =>
    invoke<StationInfo>("station_set", { choice }),
  test: (server: string) => invoke<string>("station_test", { server }),
  discover: () => invoke<FoundServer[]>("station_discover"),
};
