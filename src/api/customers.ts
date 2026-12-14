import { call, Company } from "../api";
import type { TicketData } from "./till";

// Amounts are centimes. balance > 0: the customer owes the shop; < 0: they paid in advance.
export type CustomerKind = "person" | "reseller" | "company";

export interface CustomerInput {
  id: number | null;
  name: string;
  phone: string | null;
  address: string | null;
  loyalty_card: string | null;
  kind: CustomerKind;
  nif: string | null;
  rc: string | null;
  nis: string | null;
  ai: string | null;
  credit_allowed: boolean;
  credit_limit: number;
  price_list_id: number | null;
  notes: string | null;
  active: boolean;
}

export interface CustomerRow extends CustomerInput {
  id: number;
  balance: number;
  points: number;
  created: string | null;
  reminded: string | null;
  price_list: string | null;
  // Owes more than the limit, or owes while credit is not allowed.
  over_limit: boolean;
}

export interface Aged {
  id: number;
  name: string;
  phone: string | null;
  balance: number;
  credit_limit: number;
  credit_allowed: boolean;
  d0_30: number;
  d31_60: number;
  d60: number;
  oldest_days: number;
  last_payment: string | null;
  reminded: string | null;
}

export interface CustomerDetail extends CustomerRow {
  sales_count: number;
  sales_total: number;
  last_visit: string | null;
  last_payment: string | null;
  aged: Aged | null;
}

export type EntryKind = "opening" | "sale" | "payment" | "refund" | "adjust";

export interface StatementEntry {
  id: number;
  date: string;
  kind: EntryKind;
  amount: number;
  balance: number;
  sale_id: number | null;
  method: string | null;
  note: string | null;
  user: string | null;
  ticket_total: number | null;
  origin_id: number | null;
}

export interface Statement {
  customer: CustomerRow;
  from: string | null;
  to: string | null;
  opening: number;
  debit: number;
  credit: number;
  closing: number;
  entries: StatementEntry[];
}

export interface AgedReport {
  rows: Aged[];
  total: number;
  d0_30: number;
  d31_60: number;
  d60: number;
  advances: number;
}

export interface ReminderRow {
  customer: Aged;
  over_limit: boolean;
  late: boolean;
  since_payment: number | null;
  reminded_days: number | null;
}

export type LoyaltyKind = "opening" | "earn" | "redeem" | "return" | "cancel" | "adjust";

export interface LoyaltyEntry {
  id: number;
  date: string;
  kind: LoyaltyKind;
  points: number;
  sale_id: number | null;
  note: string | null;
  user: string | null;
}

export interface LoyaltySettings {
  enabled: boolean;
  cents_per_point: number;
  points_value: number;
  min_redeem: number;
  reminder_days: number;
}

export interface CustomerSale {
  id: number;
  date: string;
  kind: "sale" | "refund";
  total: number;
  store: string | null;
  invoice: number | null;
  invoice_date: string | null;
  credit: number;
}

export interface InvoiceRow {
  number: number;
  date: string;
  sale_id: number;
  customer_id: number;
  customer: string;
  total: number;
  // A credit note (facture d'avoir) made from a refund ticket.
  credit_note: boolean;
}

export interface Invoice {
  number: number;
  date: string;
  sale_id: number;
  customer: CustomerRow;
  company: Company | null;
  ticket: TicketData;
  total_words: string;
  total_words_ar: string;
  // The invoice this credit note cancels (refund of an invoiced ticket).
  credit_of: { number: number; date: string } | null;
}

export const PAYMENT_METHODS = ["cash", "card", "edahabia", "baridimob", "transfer", "cheque"] as const;
export type PaymentMethod = (typeof PAYMENT_METHODS)[number];

export type CustomerFilter = "" | "debt" | "over_limit" | "advance" | "inactive";

export const customersApi = {
  list: (query: string, filter: CustomerFilter = "") => call<CustomerRow[]>("list_customers", { query, filter }),
  get: (id: number) => call<CustomerDetail>("get_customer", { id }),
  byCard: (code: string) => call<CustomerRow | null>("customer_by_card", { code }),
  save: (customer: CustomerInput) => call<number>("save_customer", { customer }),
  // sessionId: cash put into the drawer of this open till (cash-in there); null: the safe or the bank.
  payment: (customerId: number, amount: number, method: PaymentMethod, note: string | null, sessionId: number | null = null) =>
    call<number>("customer_payment", { customer_id: customerId, amount, method, note, session_id: sessionId }),
  adjust: (id: number, amount: number, note: string, opening: boolean, date: string | null) =>
    call<void>("customer_adjust", { id, amount, note, opening, date }),
  statement: (id: number, from: string | null, to: string | null) => call<Statement>("customer_statement", { id, from, to }),
  aged: () => call<AgedReport>("customer_aged"),
  reminders: () => call<{ days: number; rows: ReminderRow[] }>("customer_reminders"),
  remind: (id: number) => call<void>("customer_remind", { id }),
  sales: (id: number) => call<CustomerSale[]>("customer_sales", { id }),
  loyaltyHistory: (id: number) => call<LoyaltyEntry[]>("loyalty_history", { id }),
  loyaltyAdjust: (id: number, points: number, note: string) => call<void>("loyalty_adjust", { id, points, note }),
  loyaltySettings: () => call<LoyaltySettings>("loyalty_settings"),
  saveLoyaltySettings: (settings: LoyaltySettings) => call<void>("save_loyalty_settings", { settings }),
  invoice: (saleId: number, customerId: number | null = null) =>
    call<Invoice>("customer_invoice", { sale_id: saleId, customer_id: customerId }),
  invoices: (customerId: number | null = null) => call<InvoiceRow[]>("customer_invoices", { customer_id: customerId }),
};

// ---------- promotions ----------

export type PromoKind = "percent" | "amount" | "buy_get" | "bundle";
// template: a whole article, all its variants.
export type TargetKind = "product" | "template" | "category" | "brand";

export interface PromoTarget {
  kind: TargetKind;
  target_id: number;
  name?: string | null;
}

// value: percent -> hundredths of a percent (1250 = 12,5 %); amount -> centimes off each unit;
// bundle -> price in centimes of bundle_qty units. buy_get: buy_qty paid + free_qty free.
export interface Promotion {
  id: number | null;
  name: string;
  kind: PromoKind;
  value: number;
  buy_qty: number;
  free_qty: number;
  bundle_qty: number;
  date_from: string | null;
  date_to: string | null;
  days: string | null; // "12345" = Monday to Friday
  time_from: string | null;
  time_to: string | null;
  active: boolean;
  store_ids: number[];
  targets: PromoTarget[];
}

export type PromoState = "running" | "waiting" | "planned" | "ended" | "off";

export interface PromotionRow extends Promotion {
  id: number;
  state: PromoState;
  stores: string[];
  lines: number;
  given: number;
}

export const promoApi = {
  list: () => call<PromotionRow[]>("list_promotions"),
  get: (id: number) => call<Promotion>("get_promotion", { id }),
  save: (promotion: Promotion) => call<number>("save_promotion", { promotion }),
};
