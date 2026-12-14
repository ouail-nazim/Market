import { call } from "../api";

// Reservations and customer orders. Amounts in centimes.
export type ResState = "pending" | "ready" | "picked_up" | "cancelled";
export const RES_STATES: ResState[] = ["pending", "ready", "picked_up", "cancelled"];
export type ResMethod = "cash" | "card" | "edahabia" | "baridimob";
export const RES_METHODS: ResMethod[] = ["cash", "card", "edahabia", "baridimob"];

export interface ResLineInput {
  product_id: number | null;
  label: string | null;
  qty: number;
  // null: today's price of the article.
  unit_price: number | null;
}

export interface ResInput {
  id: number | null;
  customer_id: number | null;
  customer_name: string | null;
  customer_phone: string | null;
  pickup_date: string | null;
  // null: pickup date (or today) + the hold days of the settings.
  hold_until: string | null;
  lines: ResLineInput[];
  note: string | null;
}

export interface ResRow {
  id: number;
  number: string;
  created: string;
  customer_id: number | null;
  customer_name: string | null;
  customer_phone: string | null;
  pickup_date: string | null;
  hold_until: string;
  state: ResState;
  sale_id: number | null;
  deposit_outcome: "refunded" | "kept" | null;
  closed: string | null;
  note: string | null;
  expired: number;
  total: number;
  paid: number;
  items: string | null;
}

export interface ResLine {
  id: number;
  product_id: number | null;
  label: string | null;
  name: string | null;
  name_ar: string | null;
  qty: number;
  unit_price: number;
  total: number;
  track_serials: number;
  uom: string;
  stock?: number;
}

export interface ResPayment {
  id: number;
  date: string;
  kind: "deposit" | "refund";
  method: ResMethod;
  amount: number;
  session_id: number | null;
  register: string | null;
  user_name: string | null;
}

export interface ResEvent {
  id: number;
  date: string;
  kind: "created" | "updated" | "state" | "deposit" | "refund" | "expired";
  state: ResState | null;
  amount: number | null;
  note: string | null;
  user_name: string | null;
}

export interface ResDetail extends ResRow {
  created_by: string | null;
  closed_by: string | null;
  sale_total: number | null;
  sale_stamp_duty: number | null;
  lines: ResLine[];
  payments: ResPayment[];
  events: ResEvent[];
}

export interface ResKpis {
  pending: number;
  today: number;
  expired: number;
  deposits: number;
}

export interface ResFilter {
  query: string;
  state: "" | "open" | "today" | "expired" | ResState;
}

export interface ResProduct {
  id: number;
  name: string;
  name_ar: string | null;
  sale_price: number;
  max_price: number | null;
  uom: string;
  track_serials: number;
  stock: number;
  reserved: number;
}

export interface ResPlan {
  lines: { line_id: number; product_id: number; qty: number; agreed: number; price: number; total: number }[];
  goods: number;
  paid: number;
  applied: number;
  rest: number;
  excess: number;
  stamp_duty: number;
  to_pay: number;
}

export interface ResSettings {
  hold_days: number;
  expired_deposit: "refund" | "keep";
}

export interface ResTill {
  session_id: number;
  register: string;
  user_name: string;
  opened: string;
  cash: number;
}

export interface PickupInput {
  method: ResMethod;
  tendered: number | null;
  serials: string[][];
  refund_session_id: number | null;
}

export const reservationApi = {
  list: (filter: ResFilter) => call<ResRow[]>("reservation_list", { filter }),
  kpis: () => call<ResKpis>("reservation_kpis"),
  get: (id: number) => call<ResDetail>("reservation_get", { id }),
  // Units held for customers, by article id (for the till and the stock screens).
  reserved: (productIds: number[] = []) => call<Record<string, number>>("reservation_reserved", { product_ids: productIds }),
  settings: () => call<ResSettings>("reservation_settings"),
  saveSettings: (settings: ResSettings) => call<void>("reservation_settings_save", { settings }),
  customers: (query: string) => call<{ id: number; name: string; phone: string | null }[]>("reservation_customers", { query }),
  products: (query: string, customerId: number | null) => call<ResProduct[]>("reservation_products", { query, customer_id: customerId }),
  tills: () => call<ResTill[]>("reservation_cash_tills"),
  save: (reservation: ResInput) => call<number>("reservation_save", { reservation }),
  deposit: (id: number, amount: number, method: ResMethod, sessionId: number | null) =>
    call<number>("reservation_deposit", { id, amount, method, session_id: sessionId }),
  ready: (id: number, ready: boolean) => call<void>("reservation_ready", { id, ready }),
  cancel: (id: number, keepDeposit: boolean, note: string | null, method: ResMethod, sessionId: number | null) =>
    call<number>("reservation_cancel", { id, keep_deposit: keepDeposit, note, method, session_id: sessionId }),
  plan: (id: number, method: ResMethod) => call<ResPlan>("reservation_pickup_plan", { id, method }),
  pickup: (id: number, pickup: PickupInput) =>
    call<{ id: number; total: number; stamp_duty: number; change: number; applied: number; excess: number }>("reservation_pickup", { id, pickup }),
};
