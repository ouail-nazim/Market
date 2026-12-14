import { call } from "../api";
import type { Filter } from "./reports";

export type Uom = "unit" | "kg" | "l";

export interface Template {
  id: number | null;
  name: string;
  name_ar: string | null;
  category_id: number | null;
  brand_id: number | null;
  tva_rate: number;
  uom: Uom;
  by_weight: boolean;
  track_lots: boolean;
  // Followed unit by unit (IMEI); warranty given to the buyer, in months.
  track_serials?: boolean;
  warranty_months?: number;
  // Service (repair, fitting, gift wrapping…): sold at the till, never stocked.
  service?: boolean;
  // Collection ("Été 2026", "Aïd 2026"); left out = unchanged, null = none.
  season_id?: number | null;
  max_price: number | null; // centimes
  image: string | null;
  active: boolean;
}

export interface PackCode {
  code: string;
  qty: number;
  label: string | null;
}

export interface Variant {
  id: number | null;
  value_ids: number[];
  sale_price: number;
  cost_price: number; // set on creation only
  scale_code: string | null;
  active: boolean;
  barcodes: PackCode[];
  initial_qty: number;
  name: string; // read only
  stock_qty: number | null; // read only; null while a blind count hides it
  net_qty: number | null; // content of one unit, for the price per kg / litre on labels
  net_uom: "g" | "kg" | "ml" | "l" | null;
  max_price?: number | null; // legal max of this variant; null = the article's
}

export interface TemplateRow {
  id: number;
  name: string;
  name_ar: string | null;
  active: boolean;
  tva_rate: number;
  uom: Uom;
  by_weight: boolean;
  max_price: number | null; // the article's, else the highest of its variants
  category: string | null;
  category_ar?: string | null;
  brand: string | null;
  brand_ar?: string | null;
  service?: boolean;
  variants: number;
  min_price: number | null;
  max_sale_price: number | null;
  stock_qty: number | null; // null while a blind count hides it
  below_cost: number;
  barcode: string | null;
  season_id?: number | null;
  season?: string | null;
  season_ar?: string | null;
}

export interface Season {
  id: number;
  name: string;
  name_ar: string | null;
  active: number;
  templates: number;
}

// One season (id null: the articles without one), all stores together. Units are stock units.
export interface SellThrough {
  id: number | null;
  name: string;
  name_ar: string | null;
  active: number;
  templates: number;
  active_templates: number;
  received: number; // receipts and opening stock, less supplier returns
  sold: number; // less customer returns
  sold_pct: number | null; // sold / received, one decimal
  stock_qty: number | null; // null while a blind count hides part of it
  stock_cost: number | null; // centimes
  blind?: boolean;
}

export interface SeasonSalesRow {
  id: number | null;
  name: string;
  name_ar: string | null;
  qty: number;
  net_ttc: number;
  ht: number;
  cost: number;
  margin: number;
  share: number; // % of the period's net sales
}

export interface GridValue {
  id: number;
  name: string;
  name_ar: string | null;
  qty: number | null; // total of the row or column; null when a blind count hides part of it
}

export interface GridCell {
  product_id: number;
  name: string;
  name_ar: string | null;
  active: number;
  sale_price: number;
  cost_price: number;
  barcode: string | null;
  row: number; // value id of the row attribute
  col: number;
  stock: Record<string, number | null>; // by store id
  qty: number | null;
}

// Size × colour grid of an article with exactly two attributes (available false otherwise).
export interface VariantGrid {
  template_id: number;
  available: boolean;
  row_attribute?: { id: number; name: string; name_ar: string | null };
  col_attribute?: { id: number; name: string; name_ar: string | null };
  rows?: GridValue[];
  cols?: GridValue[];
  stores?: { id: number; name: string }[];
  cells?: GridCell[];
  total?: number | null;
}

export interface Category {
  id: number;
  name: string;
  name_ar: string | null;
  parent_id: number | null;
  active: boolean;
  path: string;
  path_ar?: string; // Arabic names where they exist
  depth: number;
  templates: number;
}

export interface Brand {
  id: number;
  name: string;
  name_ar: string | null;
  templates: number;
}

export interface AttrValue {
  id: number | null;
  name: string;
  name_ar: string | null;
  used?: number;
}

export interface Attribute {
  id: number | null;
  name: string;
  name_ar: string | null;
  values: AttrValue[];
}

export type ListKind = "store" | "wholesale" | "customer" | "promo";

export interface PriceList {
  id: number | null;
  name: string;
  kind: ListKind;
  store_id: number | null;
  customer_id: number | null;
  date_from: string | null;
  date_to: string | null;
  active: boolean;
}

export interface PriceListRow extends PriceList {
  id: number;
  store: string | null;
  customer: string | null;
  items: number;
  running: boolean;
}

export interface PriceItem {
  product_id: number;
  name: string;
  name_ar?: string | null;
  price: number;
  min_qty: number;
  sale_price: number;
  cost_price: number;
  max_price: number | null;
}

export interface ScaleSettings {
  scale_prefix_weight: string;
  scale_prefix_price: string;
  scale_price_unit: "centimes" | "dinars";
}

export interface Scan {
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  label_total: number | null;
  by_weight: boolean;
  uom: Uom;
}

export interface ImportRow {
  line: number;
  name: string;
  variant: string;
  barcode: string;
  sale_price: number;
  opening_qty: number;
  errors: string[];
  warnings: string[];
}

export interface ArticleCheck {
  names: { id: number; name: string; active: boolean }[];
  codes: { code: string; template_id: number; name: string }[];
}

// Server answers to a save: warnings are codes like "below_cost:<name>".
export interface Saved {
  id: number;
  warnings: string[];
}

export const catalogApi = {
  // season_id 0: the articles without a season.
  search: (q: { query: string; category_id: number | null; brand_id: number | null; archived: boolean; season_id?: number | null }) =>
    call<TemplateRow[]>("catalog_search", { ...q }),
  getTemplate: (id: number) => call<{ template: Template; variants: Variant[] }>("get_template", { id }),
  saveTemplate: (template: Template, variants: Variant[]) => call<Saved>("save_template", { template, variants }),
  archiveTemplate: (id: number, active: boolean) => call<void>("archive_template", { id, active }),
  scan: (code: string) => call<Scan | null>("catalog_scan", { code }),
  // Live duplicate check of the article form.
  check: (templateId: number | null, name: string, codes: string[]) =>
    call<ArticleCheck>("catalog_check", { template_id: templateId, name, codes }),

  listCategories: () => call<Category[]>("list_categories"),
  saveCategory: (category: { id: number | null; name: string; name_ar: string | null; parent_id: number | null; active: boolean }) =>
    call<number>("save_category", { category }),
  listBrands: () => call<Brand[]>("list_brands"),
  saveBrand: (id: number | null, name: string, name_ar: string | null) => call<number>("save_brand", { id, name, name_ar }),
  listAttributes: () => call<Attribute[]>("list_attributes"),
  saveAttribute: (attribute: Attribute) => call<number>("save_attribute", { attribute }),

  listPriceLists: () => call<PriceListRow[]>("list_price_lists"),
  getPriceList: (id: number) => call<{ list: PriceList; customer: string | null; items: PriceItem[] }>("get_price_list", { id }),
  savePriceList: (list: PriceList, items: { product_id: number; price: number; min_qty: number }[]) =>
    call<Saved>("save_price_list", { list, items }),

  settings: () => call<ScaleSettings>("catalog_settings"),
  saveSettings: (settings: ScaleSettings) => call<void>("save_catalog_settings", { settings }),

  importTemplate: () => call<string>("import_template"),
  importPreview: (filename: string, data: string) => call<ImportRow[]>("import_preview", { filename, data }),
  importApply: (filename: string, data: string) =>
    call<{ templates: number; variants: number }>("import_apply", { filename, data }),
  seedDemo: () => call<void>("seed_demo"),

  listSeasons: () => call<Season[]>("list_seasons"),
  saveSeason: (id: number | null, name: string, name_ar: string | null) => call<number>("save_season", { id, name, name_ar }),
  // Archives or restores the season and all its articles; gives the number of articles changed.
  archiveSeason: (id: number, active: boolean) => call<number>("archive_season", { id, active }),
  // Seasons read from the article names ("… – Hiver 2025"): preview, or created and set with apply.
  seasonsFromNames: (apply: boolean) =>
    call<{ name: string; name_ar: string | null; templates: number }[]>("seasons_from_names", { apply }),
  sellThrough: () => call<SellThrough[]>("season_sell_through"),
  seasonSales: (filter: Filter) => call<SeasonSalesRow[]>("season_sales", { filter }),
  // Also for a receipt typed as a grid: one product_id per cell.
  variantGrid: (templateId: number, rowAttributeId: number | null = null) =>
    call<VariantGrid>("variant_grid", { template_id: templateId, row_attribute_id: rowAttributeId }),
};
