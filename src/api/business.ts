import { call } from "../api";

// Type of shop and its feature switches (business.rs). A switched-off feature is only hidden.
export const BUSINESS_TYPES = ["sacs", "cosmetiques", "phone", "superette", "parfumerie", "vetements", "boucherie", "general"] as const;
export type BusinessType = (typeof BUSINESS_TYPES)[number];

export const FEATURES = [
  "serials", "sav", "services", "variants", "seasons", "reservations", "expiry", "weighed", "unit_price", "cutting", "loyalty", "credit",
] as const;
export type Feature = (typeof FEATURES)[number];

export interface BusinessDefaults {
  tva: number;
  uom: "unit" | "kg" | "l";
  label_format: "small" | "medium" | "large";
  receipt_footer: string;
  receipt_footer_ar: string;
  warranty_months: number;
  track_lots: boolean;
  serial_category_ids: number[];
}

export interface Business {
  kind: BusinessType;
  features: Record<Feature, boolean>;
  defaults: BusinessDefaults;
}

export interface Preset {
  features: Record<Feature, boolean>;
  defaults: BusinessDefaults;
  categories: number;
}

export const businessApi = {
  settings: () => call<Business>("business_settings"),
  presets: () => call<{ presets: Record<BusinessType, Preset>; in_use: Record<Feature, boolean> }>("business_presets"),
  save: (business: Business) => call<Business>("save_business", { business }),
  firstRun: (kind: BusinessType, demo: boolean, token: string) =>
    call<{ business: Business; demo_error?: string }>("business_first_run", { kind, demo, token }),
};
