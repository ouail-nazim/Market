import { call } from "../api";

// After-sales service and repairs. Amounts in centimes.
export type SavState = "received" | "diagnosis" | "quote_sent" | "repairing" | "ready" | "delivered" | "cancelled" | "unrepairable";
export const SAV_STATES: SavState[] = ["received", "diagnosis", "quote_sent", "repairing", "ready", "unrepairable", "delivered", "cancelled"];
// The changes a user can make by hand (the server checks the same list); delivery has its own dialog.
export const NEXT_STATES: Record<SavState, SavState[]> = {
  received: ["diagnosis", "quote_sent", "repairing", "unrepairable", "cancelled"],
  diagnosis: ["quote_sent", "repairing", "unrepairable", "received", "cancelled"],
  quote_sent: ["repairing", "diagnosis", "unrepairable", "cancelled"],
  repairing: ["ready", "quote_sent", "unrepairable"],
  ready: ["repairing"],
  unrepairable: ["repairing", "diagnosis"],
  delivered: [],
  cancelled: [],
};
export type SavMethod = "cash" | "card" | "edahabia" | "baridimob";
export const SAV_METHODS: SavMethod[] = ["cash", "card", "edahabia", "baridimob"];
export const ACCESSORIES = ["charger", "cable", "case", "sim", "memory", "box", "earphones"] as const;

export interface SavInput {
  id: number | null;
  customer_id: number | null;
  customer_name: string | null;
  customer_phone: string | null;
  device: string | null;
  imei: string | null;
  problem: string;
  accessories: string[];
  condition: string | null;
  // null keeps the stored code; "" removes it.
  unlock_code: string | null;
  estimate: number;
  promised: string | null;
  technician_id: number | null;
  diagnosis: string | null;
  labour: number;
  // null: decided by the IMEI.
  warranty: boolean | null;
  note: string | null;
}

export interface SavRow {
  id: number;
  number: string;
  created: string;
  customer_id: number | null;
  customer_name: string | null;
  customer_phone: string | null;
  device: string | null;
  imei: string | null;
  serial_id: number | null;
  warranty: number;
  problem: string;
  state: SavState;
  promised: string | null;
  technician_id: number | null;
  technician: string | null;
  estimate: number;
  labour: number;
  closed: string | null;
  late: number;
  charge: number;
  paid: number;
}

export interface SavPart {
  id: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  unit_price: number;
  total: number;
  date: string;
}

export interface SavPayment {
  id: number;
  date: string;
  kind: "deposit" | "final" | "refund";
  method: SavMethod;
  amount: number;
  session_id: number | null;
  register: string | null;
  user_name: string | null;
}

export interface SavEvent {
  id: number;
  date: string;
  kind: "created" | "updated" | "state" | "payment" | "refund" | "part_add" | "part_remove" | "supplier_sent" | "supplier_back";
  state: SavState | null;
  amount: number | null;
  note: string | null;
  user_name: string | null;
}

export interface SavDetail extends SavRow {
  accessories: string[];
  condition: string | null;
  has_unlock_code: number;
  diagnosis: string | null;
  supplier: string | null;
  supplier_sent: string | null;
  supplier_back: string | null;
  note: string | null;
  created_by: string | null;
  closed_by: string | null;
  product: string | null;
  sold_at: string | null;
  warranty_until: string | null;
  serial_state: string | null;
  parts: SavPart[];
  payments: SavPayment[];
  events: SavEvent[];
}

export interface SavDevice {
  serial_id: number;
  code: string;
  product: string;
  state: string;
  sold_at: string | null;
  warranty_until: string | null;
  under_warranty: number;
  customer_id: number | null;
  customer_name: string | null;
  customer_phone: string | null;
  tickets: number;
}

export interface SavKpis {
  open: number;
  late: number;
  ready: number;
  revenue: number;
}

export interface SavFilter {
  query: string;
  state: "" | "open" | SavState;
  technician_id: number | null;
  late: boolean;
}

export interface CashTill {
  session_id: number;
  register: string;
  user_name: string;
  opened: string;
  cash: number;
}

export const savApi = {
  list: (filter: SavFilter) => call<SavRow[]>("sav_list", { filter }),
  kpis: () => call<SavKpis>("sav_kpis"),
  get: (id: number) => call<SavDetail>("sav_get", { id }),
  technicians: () => call<{ id: number; name: string }[]>("sav_technicians"),
  device: (code: string) => call<SavDevice | null>("sav_device", { code }),
  customers: (query: string) => call<{ id: number; name: string; phone: string | null }[]>("sav_customers", { query }),
  products: (query: string) =>
    call<{ id: number; name: string; name_ar: string | null; sale_price: number; track_serials: number; stock: number }[]>("sav_products", { query }),
  tills: () => call<CashTill[]>("sav_cash_tills"),
  save: (ticket: SavInput) => call<number>("sav_save", { ticket }),
  unlockCode: (id: number) => call<string | null>("sav_unlock_code", { id }),
  setState: (id: number, state: SavState, note: string | null, method: SavMethod = "cash", sessionId: number | null = null) =>
    call<{ refund: number | null }>("sav_state", { id, state, note, method, session_id: sessionId }),
  deposit: (id: number, amount: number, method: SavMethod, sessionId: number | null) =>
    call<number>("sav_deposit", { id, amount, method, session_id: sessionId }),
  deliver: (id: number, method: SavMethod, sessionId: number | null) => call<number>("sav_deliver", { id, method, session_id: sessionId }),
  supplier: (id: number, supplier: string | null, sent: string | null, back: string | null) =>
    call<void>("sav_supplier", { id, supplier, sent, back }),
  addPart: (id: number, productId: number, qty: number, unitPrice: number | null) =>
    call<number>("sav_part_add", { id, product_id: productId, qty, unit_price: unitPrice }),
  removePart: (partId: number) => call<void>("sav_part_remove", { part_id: partId }),
};
