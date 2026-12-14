import { call } from "../api";

// Articles followed one by one (phones by IMEI). Amounts in centimes.
export type SerialState = "in_stock" | "sold" | "returned_supplier" | "defective" | "lost" | "in_transit";
export const SERIAL_STATES: SerialState[] = ["in_stock", "in_transit", "sold", "returned_supplier", "defective", "lost"];

// Turning the tracking on for an article with stock: per variant and store, the units to scan.
export interface RegisterNeed {
  product_id: number;
  name: string;
  name_ar: string | null;
  store_id: number;
  store: string;
  qty: number;
}

export interface SerialRow {
  id: number;
  code: string;
  product_id: number;
  name: string;
  name_ar: string | null;
  state: SerialState;
  store_id: number;
  store: string;
  receipt_id: number | null;
  received: string | null;
  supplier: string | null;
  unit_cost: number | null;
  sold_at: string | null;
  sale_id: number | null;
  sale_price: number | null;
  customer: string | null;
  customer_id: number | null;
  warranty_months: number;
  warranty_until: string | null;
  under_warranty: number | null;
  notes: string | null;
}

export interface SerialMove {
  date: string;
  state: SerialState;
  reason: string;
  ref: string | null;
  sale_id: number | null;
  user_name: string | null;
}

export interface SerialDetail extends SerialRow {
  moves: SerialMove[];
}

// Draft receipt: state is null until the receipt is validated.
export interface ReceiptSerial {
  product_id: number;
  code: string;
  state: SerialState | null;
  receipt_line_id?: number | null;
}

export interface LineSerial {
  code: string;
  warranty_until: string | null;
}

// "2027-12-14" → "14/12/2027", as printed on tickets and invoices.
export const dayText = (d: string) => d.slice(0, 10).split("-").reverse().join("/");

export const serialApi = {
  list: (query: string, productId: number | null = null, state: SerialState | "" = "", storeId: number | null = null) =>
    call<SerialRow[]>("serial_list", { query, product_id: productId, state, store_id: storeId }),
  get: (code: string) => call<SerialDetail>("serial_get", { code }),
  available: (productId: number) => call<{ code: string; warranty_months: number; received: string | null }[]>("serial_available", { product_id: productId }),
  notes: (code: string, notes: string | null) => call<void>("serial_notes", { code, notes }),
  receiptAdd: (receiptId: number, productId: number, code: string) =>
    call<string>("receipt_serial_add", { id: receiptId, product_id: productId, code }),
  receiptRemove: (receiptId: number, code: string) => call<void>("receipt_serial_remove", { id: receiptId, code }),
  registerNeeds: (templateId: number) => call<RegisterNeed[]>("serial_register_needs", { template_id: templateId }),
  register: (templateId: number, warrantyMonths: number, lines: { product_id: number; store_id: number; serials: string[] }[]) =>
    call<number>("serial_register", { template_id: templateId, warranty_months: warrantyMonths, lines }),
};
