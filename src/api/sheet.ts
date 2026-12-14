import { call } from "../api";
import { Uom } from "./catalog";

// Amounts in centimes. Blocks the user may not see (sales, purchases) come as null.
export type NetUom = "g" | "kg" | "ml" | "l";

export interface SheetVariant {
  id: number;
  name: string;
  name_ar: string | null;
  sale_price: number;
  cost_price: number;
  stock_qty: number | null; // null while a blind count hides it
  net_qty: number | null;
  net_uom: NetUom | null;
  active: number;
  scale_code: string | null;
  barcode: string | null;
}

export interface SalesTotals {
  qty: number;
  net: number; // TTC after discounts
  ht: number;
  cost: number;
  tickets: number;
}

export interface SalesMonth {
  month: string; // YYYY-MM
  qty: number;
  net: number;
  ht: number;
  cost: number;
}

export interface ProductSheet {
  template: {
    id: number;
    name: string;
    name_ar: string | null;
    uom: Uom;
    by_weight: number;
    tva_rate: number;
    max_price: number | null;
    image: string | null;
    active: number;
    track_serials: number;
    category: string | null;
    category_ar?: string | null;
    brand: string | null;
    brand_ar?: string | null;
    service?: number;
    season?: string | null;
    season_ar?: string | null;
  };
  variants: SheetVariant[];
  stores: { id: number; name: string; qty: number | null; blind?: boolean; shelf: string | null; last_counted: string | null; min_qty: number | null }[];
  sales: { d30: SalesTotals; d90: SalesTotals; months: SalesMonth[]; days: { day: string; qty: number }[]; last_sale: string | null } | null;
  purchases:
    | {
        receipt_id: number;
        date: string;
        supplier: string | null;
        invoice_number: string | null;
        variant: string;
        qty: number;
        free_qty: number;
        unit_cost: number; // real cost per unit, HT, after discounts and free units
        price: number; // invoice price HT before discount
        discount: number;
        tva_rate: number;
      }[]
    | null;
  suppliers:
    | { id: number; name: string; phone: string | null; ref: string | null; last_price: number | null; pack_qty: number; last_date: string | null; preferred: number; variant: string }[]
    | null;
  prices: { date: string; old_price: number; new_price: number; source: "article" | "receipt" | "import"; user_name: string | null; variant: string }[];
  promotions: { id: number; name: string; kind: string; value: number; date_from: string | null; date_to: string | null }[];
  label_queued: boolean;
}

// One article in the label queue or in a label search.
export interface LabelRow {
  product_id: number;
  template_id: number;
  name: string;
  name_ar: string | null;
  sale_price: number;
  shelf: string | null;
  category: string | null;
  category_ar?: string | null;
  reason?: "price" | "new";
  old_price?: number | null; // price on the label still on the shelf
  date?: string;
}

// What one label prints. price: the price of the session's store today (price lists included).
export interface LabelData {
  id: number;
  name: string;
  name_ar: string | null;
  sale_price: number;
  price: number;
  net_qty: number | null;
  net_uom: NetUom | null;
  scale_code: string | null;
  uom: Uom;
  by_weight: number;
  tva_rate: number;
  brand: string | null;
  brand_ar?: string | null;
  shelf: string | null;
  barcode: string | null;
}

export interface MissingCode {
  id: number;
  template_id: number;
  name: string;
  name_ar: string | null;
  sale_price: number;
  uom: Uom;
  by_weight: number;
  category: string | null;
  category_ar?: string | null;
}

export const sheetApi = {
  sheet: (templateId: number, productId: number | null, allStores: boolean) =>
    call<ProductSheet>("product_sheet", { template_id: templateId, product_id: productId, all_stores: allStores }),
  internalCode: () => call<string>("internal_code"),
  missingCodes: () => call<MissingCode[]>("missing_codes"),
  fillInternalCodes: (productIds: number[]) => call<{ product_id: number; code: string }[]>("fill_internal_codes", { product_ids: productIds }),
  labelQueue: () => call<LabelRow[]>("label_queue"),
  labelSearch: (q: { query: string; category_id: number | null; shelf: string }) => call<LabelRow[]>("label_search", { ...q }),
  labelData: (productIds: number[]) => call<LabelData[]>("label_data", { product_ids: productIds }),
  labelsPrinted: (productIds: number[]) => call<number>("labels_printed", { product_ids: productIds }),
};

// Price per kg or per litre of one unit, in centimes; null when the content is unknown.
export function unitPrice(price: number, netQty: number | null, netUom: NetUom | null): { value: number; per: "kg" | "l" } | null {
  if (!netQty || !netUom || netQty <= 0) return null;
  const base = netUom === "g" || netUom === "ml" ? netQty / 1000 : netQty;
  return { value: Math.round(price / base), per: netUom === "g" || netUom === "kg" ? "kg" : "l" };
}
