import { call } from "../api";
import type { Attachment } from "./stock";

// Amounts in centimes. Balance: what we owe the supplier (negative: we paid in advance).
export interface Supplier {
  id: number | null;
  name: string;
  phone: string | null;
  phone2: string | null;
  address: string | null;
  wilaya: string | null;
  nif: string | null;
  rc: string | null;
  nis: string | null;
  ai: string | null;
  contact: string | null;
  payment_days: number;
  notes: string | null;
  opening_balance: number;
  active: boolean | number;
}

export interface SupplierRow extends Supplier {
  id: number;
  created: string;
  balance: number;
  overdue: number;
  products?: number;
  last_receipt?: string | null;
}

export interface SupplierOption {
  id: number;
  name: string;
  payment_days: number;
}

export interface CatalogueItem {
  supplier_id: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  barcode: string | null;
  ref: string | null;
  last_price: number | null;
  pack_qty: number;
  last_date: string | null;
  preferred: number;
  cost_price: number;
  sale_price: number;
  stock_qty: number;
  tva_rate: number;
  track_lots: number;
  supplier_name?: string;
}

export type PaymentMethod = "cash" | "cheque" | "transfer";
export const PAYMENT_METHODS: PaymentMethod[] = ["cash", "cheque", "transfer"];

export interface PaymentInput {
  supplier_id?: number;
  amount: number;
  method: PaymentMethod;
  reference: string | null;
  date: string | null;
  note: string | null;
  // Cash taken from this open till session (none: from the safe or the bank).
  session_id?: number | null;
}

// An open till a cash payment can be taken from, with the cash in its drawer.
export interface CashSource {
  session_id: number;
  register: string;
  user_name: string;
  opened: string;
  cash: number;
}

export interface AgedRow {
  id: number;
  name: string;
  balance: number;
  d0_30: number;
  d31_60: number;
  d61_90: number;
  d90: number;
  oldest_days: number;
}

export interface Aged {
  rows: AgedRow[];
  total: number;
  d0_30: number;
  d31_60: number;
  d61_90: number;
  d90: number;
}

export interface Payment {
  id: number;
  supplier_id: number;
  supplier_name: string;
  receipt_id: number | null;
  date: string;
  amount: number;
  method: PaymentMethod;
  reference: string | null;
  note: string | null;
  cancelled: number;
  created: string;
  user_name: string | null;
  store_name: string | null;
  // The till the cash was taken from.
  till: string | null;
}

export interface SupplierReceipt {
  id: number;
  date: string;
  validated: string | null;
  store_id: number;
  store_name: string | null;
  reference: string | null;
  invoice_number: string | null;
  invoice_date: string | null;
  order_id: number | null;
  state: "draft" | "done" | "cancelled";
  total: number;
  total_ht: number;
  total_tva: number;
  on_account: number;
  user_name: string | null;
  lines: number;
  returned: number;
  attachments: number;
}

export type CreditReason = "year_end" | "price_error" | "rebate" | "damaged" | "other";
export const CREDIT_REASONS: CreditReason[] = ["year_end", "price_error", "rebate", "damaged", "other"];

export interface CreditInput {
  supplier_id: number;
  date: string | null;
  number: string | null;
  reason: CreditReason;
  note: string | null;
  amount_ht: number;
  tva_rate: number;
}

export interface Credit extends CreditInput {
  id: number;
  date: string;
  tva: number;
  total: number;
  cancelled: number;
  created: string;
  user_name: string | null;
}

export interface RegisterRow {
  kind: "receipt" | "return" | "credit";
  id: number;
  date: string;
  supplier: string | null;
  nif: string | null;
  rc: string | null;
  number: string | null;
  reason?: CreditReason;
  with_tva: number;
  ht: number;
  tva_9: number;
  tva_19: number;
  base_0: number;
  base_9: number;
  base_19: number;
  stamp: number;
  ttc: number;
}

export interface Register {
  from: string;
  to: string;
  rows: RegisterRow[];
  totals: { ht: number; tva_9: number; tva_19: number; tva: number; stamp: number; ttc: number; base_0: number; base_9: number; base_19: number; untaxed: number };
}

export interface StatementLine {
  date: string;
  kind: "opening" | "receipt" | "return" | "credit" | "payment_cash" | "payment_cheque" | "payment_transfer";
  doc_id: number | null;
  ref: string | null;
  debit: number;
  credit: number;
  balance: number;
}

export interface Statement {
  supplier: SupplierRow;
  from: string | null;
  to: string | null;
  opening: number;
  lines: StatementLine[];
  debit: number;
  credit: number;
  closing: number;
}

export type OrderState = "draft" | "sent" | "partial" | "received" | "cancelled";

export interface OrderHead {
  id: number;
  store_id: number;
  store_name: string;
  supplier_id: number;
  supplier_name: string;
  state: OrderState;
  created: string;
  sent: string | null;
  expected_date: string | null;
  note: string | null;
  total: number;
  total_tva: number;
  user_name: string | null;
  lines: number;
}

export interface OrderLine {
  id?: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  barcode?: string | null;
  ref: string | null;
  pack_qty: number;
  qty: number;
  unit_price: number;
  tva_rate?: number;
  received?: number;
  stock_qty?: number;
  last_price?: number | null;
}

export interface Order extends Omit<OrderHead, "lines"> {
  supplier: SupplierRow;
  lines: OrderLine[];
  receipts: { id: number; date: string; validated: string | null; state: string; total: number; invoice_number: string | null }[];
}

export interface Suggestion {
  product_id: number;
  name: string;
  name_ar: string | null;
  ref: string | null;
  pack_qty: number;
  unit_price: number;
  tva_rate: number;
  stock: number;
  min_qty: number;
  max_qty: number;
  qty: number;
}

export interface Summary {
  owed: number;
  late: number;
  suppliers_owed: number;
  open_orders: number;
  bought_month: number;
  paid_month: number;
}

// Charges of the shop (rent, electricity, wages…), in the income statement and, unpaid, in the zakat debts.
export type ExpenseCategory = "rent" | "electricity" | "water" | "salaries" | "transport" | "telecom" | "maintenance" | "taxes" | "other";
export const EXPENSE_CATEGORIES: ExpenseCategory[] =
  ["rent", "electricity", "water", "salaries", "transport", "telecom", "maintenance", "taxes", "other"];
export type ExpenseSource = "safe" | "bank" | "till" | "unpaid";

export interface ExpenseInput {
  date: string | null;
  category: ExpenseCategory;
  label: string | null;
  amount: number;
  source: ExpenseSource;
  reference: string | null;
  session_id: number | null;
}

export interface Expense {
  id: number;
  date: string;
  category: ExpenseCategory;
  label: string | null;
  amount: number;
  source: ExpenseSource;
  reference: string | null;
  paid_date: string | null;
  cancelled: number;
  created: string;
  user_name: string | null;
  store_name: string | null;
  till: string | null;
}

export interface Expenses {
  expenses: Expense[];
  months: { month: string; total: number; unpaid: number }[];
  total: number;
  by_category: { category: ExpenseCategory; amount: number }[];
  unpaid: number;
}

export const expensesApi = {
  list: (from: string, to: string) => call<Expenses>("expense_list", { filter: { from, to } }),
  add: (expense: ExpenseInput) => call<number>("expense_add", { expense }),
  pay: (id: number, payment: Pick<ExpenseInput, "source" | "reference" | "session_id">) =>
    call<void>("expense_pay", { id, payment }),
  // till_back: the cash went back into its till (true), or its session is closed (false).
  cancel: (id: number) => call<{ till_back: boolean | null }>("expense_cancel", { id }),
};

export const purchaseApi = {
  summary: () => call<Summary>("purchase_summary"),
  suppliers: (query: string, inactive = false) => call<SupplierRow[]>("supplier_list", { query, inactive }),
  options: () => call<SupplierOption[]>("supplier_options"),
  supplier: (id: number) => call<SupplierRow>("supplier_get", { id }),
  saveSupplier: (supplier: Supplier) => call<number>("supplier_save", { supplier: { ...supplier, active: !!supplier.active } }),

  catalogue: (supplierId: number) => call<CatalogueItem[]>("supplier_products", { supplier_id: supplierId }),
  productSuppliers: (productId: number) => call<CatalogueItem[]>("product_suppliers", { product_id: productId }),
  saveItem: (item: { supplier_id: number; product_id: number; ref: string | null; last_price: number | null; pack_qty: number; preferred: boolean }) =>
    call<void>("supplier_product_save", { item }),
  removeItem: (supplierId: number, productId: number) =>
    call<void>("supplier_product_remove", { supplier_id: supplierId, product_id: productId }),

  receipts: (supplierId: number) => call<SupplierReceipt[]>("supplier_receipts", { supplier_id: supplierId }),
  payments: (supplierId: number | null) => call<Payment[]>("supplier_payments", { supplier_id: supplierId }),
  pay: (payment: PaymentInput) => call<number>("supplier_payment_add", { payment }),
  // till_back: the cash went back into its till (true), or its session is closed (false).
  cancelPayment: (id: number) => call<{ till_back: boolean | null }>("supplier_payment_cancel", { id }),
  cashSources: () => call<CashSource[]>("purchase_cash_sources"),
  aged: () => call<Aged>("supplier_aged"),
  statement: (supplierId: number, from: string | null, to: string | null) =>
    call<Statement>("supplier_statement", { supplier_id: supplierId, from, to }),

  orders: (supplierId: number | null = null, state = "") => call<OrderHead[]>("po_list", { supplier_id: supplierId, state }),
  order: (id: number) => call<Order>("po_get", { id }),
  saveOrder: (order: { id: number | null; supplier_id: number; expected_date: string | null; note: string | null; lines: { product_id: number; qty: number; unit_price: number; tva_rate?: number }[] }) =>
    call<number>("po_save", { order }),
  sendOrder: (id: number) => call<void>("po_send", { id }),
  cancelOrder: (id: number) => call<void>("po_cancel", { id }),
  receiveOrder: (id: number) => call<number>("po_receive", { id }),
  suggest: (supplierId: number) => call<Suggestion[]>("po_suggest", { supplier_id: supplierId }),

  credits: (supplierId: number) => call<Credit[]>("supplier_credits", { supplier_id: supplierId }),
  addCredit: (credit: CreditInput) => call<number>("supplier_credit_add", { credit }),
  cancelCredit: (id: number) => call<void>("supplier_credit_cancel", { id }),
  attachments: (supplierId: number) => call<Attachment[]>("supplier_attachments", { supplier_id: supplierId }),
  register: (from: string, to: string) => call<Register>("purchase_register", { from, to }),
};
