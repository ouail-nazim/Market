import { call } from "../api";
import { Report, TicketData, TvaRow } from "./till";

// Amounts are centimes; dates are YYYY-MM-DD.
export interface Filter {
  from: string;
  to: string;
  store_id: number | null;
  register_id: number | null;
  user_id: number | null;
}

export interface Summary {
  tickets: number;
  refunds_count: number;
  gross: number;
  discounts: number;
  promotions: number;
  sales_ttc: number;
  refunds: number;
  net_ttc: number;
  stamp_duty: number;
  collected: number;
  ht: number;
  tva_total: number;
  tva: TvaRow[];
  cogs: number;
  margin: number;
  payments: Record<string, number>;
  sales_payments: Record<string, number>;
  cash_in: number;
  cash_out: number;
  customer_payments: number;
}

export interface Company {
  name?: string | null;
  legal_form?: string | null;
  capital?: string | null;
  address?: string | null;
  phone?: string | null;
  email?: string | null;
  rc?: string | null;
  nif?: string | null;
  nis?: string | null;
  ai?: string | null;
}

export interface Scope {
  from: string;
  to: string;
  store: string | null;
  register: string | null;
  cashier: string | null;
}

export interface ProductRow {
  product_id: number;
  name: string;
  name_ar: string | null;
  category_id: number | null;
  category: string | null;
  category_ar: string | null;
  qty: number;
  net_ttc: number;
  ht: number;
  cost: number;
  margin: number;
}

export interface OpenTill {
  session_id: number;
  register: string;
  cashier: string;
  opened: string;
  expected_cash: number;
  tickets: number;
}

export interface Dashboard {
  current: Summary;
  previous: Summary;
  last_week: Summary | null;
  days: number;
  series: { day: string; net: number; tickets: number; margin: number }[];
  hours: { hour: number; net: number; tickets: number }[];
  top_products: ProductRow[];
  categories: ProductRow[];
  open_tills: OpenTill[];
  expected_cash: number;
  out_of_stock: number;
  below_min: number;
  customer_debts: number;
  debtors: number;
}

export interface PeriodRow {
  period: string;
  // Register or cashier name when grouped by register or cashier.
  label?: string | null;
  summary: Summary;
}

export type Grouping = "day" | "month" | "hour" | "register" | "cashier";

export interface VatMonth {
  month: string;
  sales: TvaRow[];
  collected: number;
  ht: number;
  ttc: number;
  stamp_duty: number;
  deductible: { rate: number; base: number; tva: number }[];
  credit_notes: number;
  deductible_total: number;
  previous_credit: number;
  due: number;
  credit: number;
}

export interface Vat {
  company: Company;
  scope: Scope;
  months: VatMonth[];
}

export interface TicketRow {
  id: number;
  date: string;
  kind: "sale" | "refund";
  total: number;
  stamp_duty: number;
  discount: number;
  register: string | null;
  cashier: string | null;
  customer: string | null;
  lines: number;
  methods: string[] | null;
}

export interface ZRow {
  number: number;
  date: string;
  opened: string;
  closed: string | null;
  store: string;
  register: string;
  cashier: string;
  expected_cash: number | null;
  counted_cash: number | null;
  gap: number | null;
  tickets: number;
  net_total: number;
}

export interface Daily {
  day: string;
  company: Company;
  scope: Scope;
  total: Summary;
  registers: { register_id: number; register: string | null; summary: Summary }[];
  z: ZRow[];
  open_tills: OpenTill[];
}

// Repairs delivered (SAV): charged to the customer (labour + parts, 0 under warranty) and the parts' cost.
export interface SavSum {
  count: number;
  labour: number;
  parts: number;
  revenue: number;
  parts_cost: number;
  margin: number;
}

export interface Income {
  company: Company;
  scope: Scope;
  total: Summary;
  rows: (PeriodRow & { expenses: number; sav: SavSum; result: number })[];
  // The charges and repairs of the shop: none when the statement is of one till or one cashier.
  with_expenses: boolean;
  expenses: number;
  kept_deposits?: number;
  sav: SavSum;
  result: number;
  expenses_by_category: { category: string; amount: number }[];
}

export interface SlowRow {
  product_id: number;
  name: string;
  name_ar: string | null;
  cost_price: number;
  qty: number;
  value: number;
  last_sale: string | null;
}

export interface ZakatInput {
  date: string;
  gold_price: number;
  stock_value: number;
  cash: number;
  bank: number;
  receivables: number;
  other_assets: number;
  supplier_debts: number;
  other_debts: number;
  note: string | null;
}

export interface ZakatResult {
  nissab: number;
  assets: number;
  debts: number;
  net: number;
  reached: boolean;
  due: number;
}

export interface ZakatRow extends ZakatInput, ZakatResult {
  id: number;
  created: string;
  user: string | null;
  company?: Company;
}

export interface Filters {
  stores: { id: number; name: string }[];
  registers: { id: number; name: string; store_id: number }[];
  cashiers: { id: number; name: string }[];
}

export const reportsApi = {
  filters: () => call<Filters>("rep_filters"),
  dashboard: (filter: Filter) => call<Dashboard>("rep_dashboard", { filter }),
  journal: (filter: Filter, granularity: Grouping) =>
    call<{ rows: PeriodRow[]; total: Summary }>("rep_journal", { filter, granularity }),
  tickets: (filter: Filter) => call<TicketRow[]>("rep_tickets", { filter }),
  ticket: (id: number) => call<TicketData>("rep_ticket", { id }),
  zList: (filter: Filter) => call<ZRow[]>("rep_z_list", { filter }),
  z: (number: number) => call<{ report: Report; company: Company }>("rep_z", { number }),
  daily: (day: string, storeId: number | null) => call<Daily>("rep_daily", { day, store_id: storeId }),
  income: (filter: Filter, granularity: "day" | "month") => call<Income>("rep_income", { filter, granularity }),
  vat: (filter: Filter) => call<Vat>("rep_vat", { filter }),
  products: (filter: Filter) =>
    call<{ products: ProductRow[]; categories: ProductRow[]; company: Company; scope: Scope }>("rep_products", { filter }),
  slowMovers: (days: number, storeId: number | null) => call<SlowRow[]>("rep_slow_movers", { days, store_id: storeId }),
  zakatPrefill: () => call<Partial<ZakatInput> & { stock_value_sale?: number }>("rep_zakat_prefill"),
  zakatPreview: (input: ZakatInput) => call<ZakatResult>("rep_zakat_preview", { input }),
  zakatSave: (input: ZakatInput) => call<number>("rep_zakat_save", { input }),
  zakatList: () => call<ZakatRow[]>("rep_zakat_list"),
  zakatGet: (id: number) => call<ZakatRow>("rep_zakat_get", { id }),
};
