import { call, Post } from "../api";
import { LineSerial } from "./serial";

// Amounts are centimes.
export interface Count {
  denomination: number;
  count: number;
}

export interface SessionHeader {
  session_id: number;
  company: string | null;
  nif: string | null;
  rc: string | null;
  nis: string | null;
  ai: string | null;
  company_address: string | null;
  store: string;
  store_address: string | null;
  register: string;
  cashier: string;
  opened: string;
  closed: string | null;
  opening_float: number;
}

export interface TillState {
  // auto_print: the ticket is printed after each payment (option of the register).
  // post_id / post_name: the post the session was opened on.
  session: (SessionHeader & { register_id: number; auto_print: boolean; post_id?: string | null; post_name?: string | null }) | null;
  // in_use: open and active in the last 30 minutes; taking it over needs a manager for a cashier.
  // open_on: the post the open session runs on.
  registers: { id: number; name: string; busy_by: string | null; in_use?: boolean; open_on?: string | null }[];
  denominations: number[];
  // This post (Admin › Postes); null on an unknown post while the post control is off.
  post?: Post | null;
}

export const METHODS = ["cash", "card", "edahabia", "baridimob", "credit", "voucher", "points"] as const;
export type Method = (typeof METHODS)[number];

export interface LineIn {
  product_id: number;
  qty: number;
  label_total?: number | null;
  label?: string | null;
  price?: number | null;
  discount?: number;
  // Articles followed by serial number: one code per unit, in stock in this store.
  serials?: string[];
}

export interface PaymentIn {
  method: Method;
  amount: number;
  tendered?: number | null;
}

export interface TvaRow {
  rate: number;
  total: number;
  base: number;
  tva: number;
}

export interface QuoteLine {
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  list_price: number;
  unit_price: number;
  discount: number;
  // Best running promotion of the line, already taken out of the total.
  promo_discount: number;
  promotion_id: number | null;
  promotion: string | null;
  total: number;
  tva_rate: number;
}

export interface Quote {
  lines: QuoteLine[];
  subtotal: number;
  discount: number;
  promotions: number;
  goods: number;
  tva: TvaRow[];
  cash_part: number;
  stamp_duty: number;
  cash_due: number;
  change: number;
}

export interface Scan {
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  label_total: number | null;
  by_weight: boolean;
  uom: "unit" | "kg" | "l";
  weighed: boolean;
  track_serials?: boolean;
  // Set when the code scanned was a serial (IMEI) in stock here.
  serial?: string;
  // Stock of this store and units held for customers' reservations.
  stock_qty?: number;
  reserved?: number;
}

// Search result at the till: price of this store today, per kg for an article sold by weight.
export interface TillProduct {
  id: number;
  name: string;
  name_ar: string | null;
  barcode: string | null;
  price: number;
  uom: "unit" | "kg" | "l";
  by_weight: boolean;
  stock_qty: number;
  service?: boolean; // a service: no stock
  track_serials?: boolean;
  reserved?: number; // units held for customers' reservations
}

export interface SaleResult {
  id: number;
  total: number;
  stamp_duty: number;
  change: number;
  // Refunds only: how the money went back (negative amounts).
  cash?: number;
  credit?: number;
  points?: number;
  advance?: boolean;
}

export interface TicketLine {
  id: number;
  product_id: number;
  name: string | null;
  name_ar: string | null;
  qty: number;
  unit_price: number;
  discount: number;
  total: number;
  tva_rate: number;
  refunded: number;
  promo_discount?: number;
  promotion?: string | null;
  serials?: LineSerial[];
  uom?: "unit" | "kg" | "l";
  by_weight?: boolean;
}

export interface TicketData extends Partial<SessionHeader> {
  id: number;
  date: string;
  kind: "sale" | "refund";
  origin_id: number | null;
  subtotal: number;
  discount: number;
  stamp_duty: number;
  total: number;
  customer: string | null;
  customer_id?: number | null;
  customer_kind?: "person" | "reseller" | "company" | null;
  customer_balance?: number | null;
  customer_points?: number | null;
  invoice?: string | null;
  points_added?: number;
  points_removed?: number;
  lines: TicketLine[];
  payments: { method: Method; amount: number; tendered: number | null }[];
  tva: TvaRow[];
  // The sale of an exchange: its refund, the goods given back.
  returned?: TicketData;
}

// Goods given back in an exchange: lines of the earlier ticket (a serial line gives back its serial).
export interface ExchangeBack {
  origin_id: number;
  lines: { line_id: number; qty: number; defective?: boolean }[];
}

// Returned value (without the points), new goods and the difference: > 0 the customer pays it,
// < 0 the customer gets it back: first off the debt of a credit ticket (debt_back), the rest money_back.
export interface ExchangeQuote extends Quote {
  returned: number;
  points_back: number;
  paid_part: number;
  owed: number;
  carried: number;
  difference: number;
  debt_back: number;
  money_back: number;
  over: number;
  customer_id: number | null;
}

export interface ExchangeResult extends SaleResult {
  refund_id: number;
  returned: number;
  new: number;
  difference: number;
  cash_back: number;
  advance_back: number;
  debt_back: number;
  points_back: number;
}

export interface Report extends SessionHeader {
  tickets: number;
  sales_total: number;
  refunds_count: number;
  refunds_total: number;
  // Exchanges: each one is also counted as a refund and a ticket.
  exchanges?: number;
  // Deposits of reservations deducted at pickup: part of payments.voucher.
  reservation_deposits?: number;
  cash_refunds: number;
  net_total: number;
  stamp_duty: number;
  discounts: number;
  promotions?: number;
  cancellations: number;
  deleted_lines: number;
  drawer_openings: number;
  payments: Record<Method, number>;
  tva: TvaRow[];
  cash_in: number;
  cash_out: number;
  // Cash paid on notebooks into this drawer; the per-method list has every method (card, Edahabia…).
  customer_payments: number;
  customer_payments_by_method?: Partial<Record<string, number>>;
  customer_payments_total?: number;
  expected_cash?: number;
  // Z report only
  number?: number;
  counted_cash?: number;
  gap?: number;
  counts?: Count[];
  gap_approved_by?: string | null;
  closed_by?: string | null;
  // Taken over while its cashier was still using it (with a manager's approval), not a forgotten till.
  taken_in_use?: boolean;
}

export interface SaleRow {
  id: number;
  date: string;
  kind: "sale" | "refund";
  total: number;
  customer: string | null;
  register: string | null;
}

export interface ZRow {
  number: number;
  date: string;
  store: string;
  register: string;
  cashier: string;
  gap: number | null;
  counted_cash: number | null;
}

export type JournalRow = {
  period: string;
  sales: number;
  refunds: number;
  refunds_total: number;
  stamp_duty: number;
  total: number;
} & Record<Method, number>;

export interface HeldRow {
  id: number;
  created: string;
  label: string | null;
  user: string;
  lines: number;
  units?: number;
}

// An open till of the store and the cash in its drawer.
export interface CashSource {
  session_id: number;
  register: string;
  user_name: string;
  opened: string;
  cash: number;
}

// Amounts in centimes.
export interface TillSettings {
  stamp_free_up_to: number;
  stamp_step: number;
  stamp_limit_1: number;
  stamp_rate_1: number;
  stamp_limit_2: number;
  stamp_rate_2: number;
  stamp_rate_3: number;
  stamp_min: number;
  cash_gap_threshold: number;
}

export const tillApi = {
  settings: () => call<TillSettings>("till_settings"),
  saveSettings: (settings: TillSettings) => call<void>("save_till_settings", { settings }),
  state: () => call<TillState>("till_state"),
  openSession: (registerId: number, counts: Count[]) =>
    call<number>("session_open", { register_id: registerId, counts }),
  takeOver: (registerId: number, counts: Count[]) =>
    call<{ z: Report; session_id: number }>("session_take_over", { register_id: registerId, counts }),
  closeSession: (counts: Count[]) => call<Report>("session_close", { counts }),
  xReport: () => call<Report>("x_report"),
  zReport: (number: number) => call<Report>("z_report", { number }),
  zReports: () => call<ZRow[]>("z_reports"),
  scan: (code: string) => call<Scan | null>("till_scan", { code }),
  search: (query: string) => call<TillProduct[]>("till_search", { query }),
  quote: (lines: LineIn[], customerId: number | null, discount: number, payments: PaymentIn[] = []) =>
    call<Quote>("till_quote", { lines, customer_id: customerId, discount, payments }),
  authorize: (action: string, uid: string, details: unknown = null) =>
    call<void>("till_authorize", { action, uid, details }),
  createSale: (sale: { uid: string; lines: LineIn[]; customer_id: number | null; discount: number; payments: PaymentIn[] }) =>
    call<SaleResult>("create_sale", { sale }),
  // A serial line gives back its serials; defective: they are set aside, not put back in stock.
  // Paid back the way the ticket was paid; credit above today's debt: excess = "cash" or "advance" (manager).
  refund: (refund: { uid: string; origin_id: number; lines: { line_id: number; qty: number; defective?: boolean }[] }, excess?: "cash" | "advance") =>
    call<SaleResult>("refund_sale", { refund, ...(excess ? { excess } : {}) }),
  exchangeQuote: (back: ExchangeBack, lines: LineIn[], customerId: number | null, discount: number, payments: PaymentIn[] = []) =>
    call<ExchangeQuote>("exchange_quote", { refund: back, sale: { lines, customer_id: customerId, discount, payments } }),
  // One refund + one sale; `to`: what the customer gets back goes in cash or stays as an advance on the notebook.
  exchange: (uid: string, back: ExchangeBack, sale: { lines: LineIn[]; customer_id: number | null; discount: number; payments: PaymentIn[] }, to?: "cash" | "advance") =>
    call<ExchangeResult>("exchange_sale", { refund: { ...back, uid: `${uid}:back` }, sale: { ...sale, uid }, ...(to ? { back: to } : {}) }),
  ticket: (id: number) => call<TicketData>("sale_ticket", { id }),
  sales: (id: number | null = null) => call<SaleRow[]>("till_sales", { id }),
  hold: (label: string | null, data: unknown) => call<number>("hold_ticket", { label, data }),
  held: () => call<HeldRow[]>("held_tickets"),
  resume: <T>(id: number) => call<T>("resume_ticket", { id }),
  cashMovement: (kind: "in" | "out", amount: number, reason: string) =>
    call<number>("cash_movement", { kind, amount, reason }),
  openDrawer: () => call<void>("open_drawer"),
  // sessionId: cash put into the drawer of that open till (office, no till of one's own); null: the safe.
  customerPayment: (customerId: number, amount: number, method = "cash", note: string | null = null, sessionId: number | null = null) =>
    call<number>("customer_payment", { customer_id: customerId, amount, method, note, session_id: sessionId }),
  customerPaymentTills: () => call<CashSource[]>("customer_payment_tills"),
  setAutoPrint: (registerId: number, on: boolean) => call<void>("register_auto_print", { register_id: registerId, on }),
  journal: (granularity: "day" | "month", storeId: number | null, registerId: number | null) =>
    call<JournalRow[]>("journal", { granularity, store_id: storeId, register_id: registerId }),
};

export function newUid(): string {
  return crypto.randomUUID() as string;
}
