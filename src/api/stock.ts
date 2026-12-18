import { call } from "../api";
import { Company, Filter, Scope } from "./reports";
import { LabelData } from "./sheet";
import { ReceiptSerial } from "./serial";

// Amounts in centimes; quantities may be decimal (kg).
export interface StockLevel {
  product_id: number;
  template_id?: number;
  name: string;
  name_ar: string | null;
  barcode: string | null;
  // null, with blind set, while a blind count hides it from this user.
  qty: number | null;
  cost_price: number;
  value: number | null;
  blind?: boolean;
  min_qty: number;
  max_qty: number;
  track_lots: number;
  track_serials: number;
  expiring: number;
  // VAT of the article: the default VAT of a purchase line.
  tva_rate?: number;
  uom?: "unit" | "kg" | "l";
  sale_price?: number;
  // Held by open customer reservations of the store.
  reserved?: number;
}

export type LevelFilter = "" | "negative" | "below_min" | "expiring";
export type DocState = "draft" | "done" | "cancelled";
export type TransferState = "draft" | "sent" | "received" | "cancelled";
export type AdjustReason = "breakage" | "expired" | "waste" | "theft" | "internal_use" | "tester" | "correction";
export const ADJUST_REASONS: AdjustReason[] = ["expired", "breakage", "waste", "theft", "internal_use", "tester", "correction"];

export interface Scan {
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
}

export interface ReceiptHead {
  id: number;
  date: string;
  supplier_id: number | null;
  supplier: string | null;
  reference: string | null;
  invoice_number: string | null;
  order_id: number | null;
  state: DocState;
  // TTC once validated (what is owed).
  total: number;
  total_ht?: number;
  with_tva?: number;
  invoice_date?: string | null;
  user_name: string | null;
  lines: number;
  attachments?: number;
}

export interface Attachment {
  id: number;
  receipt_id: number;
  name: string;
  mime: string;
  size: number;
  created: string;
  user_name: string | null;
  invoice_number?: string | null;
  invoice_date?: string | null;
  validated?: string | null;
  receipt_date?: string;
  state?: DocState;
}

// qty: units paid; free_qty: free units (UG); price: unit price HT as printed; discount in %;
// packs × pack_size gives qty when typed in packs; unit_cost: real cost HT of one unit (computed by the server).
export interface ReceiptLine {
  id?: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  unit_cost: number;
  lot_code: string | null;
  expiry: string | null;
  track_lots: number;
  track_serials?: number;
  returned?: number;
  order_line_id?: number | null;
  // Sale price to set on validation (null: unchanged).
  new_sale_price?: number | null;
  sale_price?: number;
  cost_price?: number;
  max_price?: number | null;
  // The supplier's price before this receipt.
  last_price?: number | null;
  pack_qty?: number | null;
  supplier_ref?: string | null;
  price: number;
  discount: number;
  free_qty: number;
  tva_rate: number;
  packs?: number | null;
  pack_size?: number | null;
  product_tva?: number;
  barcode?: string | null;
}

export interface ReceiptFooter {
  discount_pct: number;
  discount_amount: number;
  costs: number;
  costs_label: string | null;
  costs_tva: number;
  costs_on_invoice: boolean | number;
  stamp: number;
  paper_total: number | null;
}

export interface Receipt extends Omit<ReceiptHead, "lines" | "attachments">, ReceiptFooter {
  invoice_date: string | null;
  validated: string | null;
  on_account: number;
  order_state: string | null;
  store_id: number;
  total_ht: number;
  total_tva: number;
  with_tva: number;
  lines: ReceiptLine[];
  taxes: { rate: number; base: number; tva: number }[];
  attachments: Attachment[];
  serials: ReceiptSerial[];
}

export interface ReceiptPay {
  amount: number;
  method: "cash" | "cheque" | "transfer";
  reference: string | null;
  // Cash taken from this open till session (none: from the safe).
  session_id?: number | null;
}

export interface TransferHead {
  id: number;
  from_store_id: number;
  from_store: string;
  to_store_id: number;
  to_store: string;
  state: TransferState;
  note: string | null;
  created: string;
  sent: string | null;
  received: string | null;
  user_name: string | null;
  lines: number;
}

export interface TransferLine {
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  lot_code?: string | null;
  expiry?: string | null;
  // Serial article: the codes sent, one per unit (the quantity is their number).
  track_serials?: number;
  serials?: string[];
}

export interface Transfer extends Omit<TransferHead, "lines"> {
  lines: TransferLine[];
}

export interface Adjustment {
  id: number;
  date: string;
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  unit_cost: number | null;
  reason: string;
  lot_code: string | null;
  user_name: string | null;
}

export type InventoryScope = "full" | "categories" | "brands" | "zones" | "products" | "rotating";
export type RotatingBy = "oldest" | "value" | "negative";
export type NotCounted = "keep" | "zero";

// Names of what the scope covers: categories / brands / zones, the number of articles, or the rotating rule.
export type ScopeNames = { name: string; name_ar: string | null }[] | number | { n: number; by: RotatingBy } | null;

export interface InventoryHead {
  id: number;
  name: string;
  state: DocState;
  created: string;
  validated: string | null;
  started: string | null;
  scope: InventoryScope;
  scope_names: ScopeNames;
  blind: number;
  not_counted: NotCounted | null;
  store_name: string;
  user_name: string | null;
  validated_by_name: string | null;
  lines: number;
  counted: number;
  to_recount: number;
  // Validated inventories only, and hidden from blind counters.
  net_value?: number | null;
}

// expected, gap… are missing when the count is blind for this user.
export interface InventoryLine {
  product_id: number;
  lot_id: number;
  by_lot: number;
  lot_code: string | null;
  expiry: string | null;
  name: string;
  name_ar: string | null;
  barcode: string | null;
  shelf: string | null;
  uom: string | null;
  by_weight: number | null;
  track_serials?: number | null; // counted by scanning its serials only
  counted: number | null;
  round: number;
  recount: number;
  cost_price: number;
  sale_price: number;
  entries: number;
  counted_by: string | null;
  snapshot?: number;
  moved?: number;
  expected?: number;
  gap?: number | null;
  gap_value?: number | null;
  gap_sale?: number | null;
}

export interface InventoryTotals {
  losses: number;
  gains: number;
  net: number;
  losses_sale: number;
  gains_sale: number;
  net_sale: number;
}

export interface Inventory extends Omit<InventoryHead, "lines"> {
  see_expected: boolean;
  ended: string | null;
  lines: InventoryLine[];
  totals: InventoryTotals | null;
  people: { name: string | null; entries: number; first: string; last: string; devices: string | null }[];
}

export interface InventoryInput {
  name: string;
  scope: InventoryScope;
  ids: number[];
  zones: string[];
  blind: boolean;
  rotating_n: number | null;
  rotating_by: RotatingBy | null;
}

export interface CountEntry {
  id: number;
  product_id: number;
  lot_id: number;
  lot_code: string | null;
  qty: number;
  mode: "add" | "set";
  round?: number;
  date: string;
  device?: string | null;
  zone: string | null;
  undone: number;
  name?: string;
  name_ar?: string | null;
  uom?: string | null;
  user_name?: string | null;
}

export interface CountScreen extends Omit<InventoryHead, "scope_names" | "net_value"> {
  mine: CountEntry[];
  recount: { product_id: number; lot_id: number; lot_code: string | null; name: string; name_ar: string | null; shelf: string | null }[];
  zones: { shelf: string; lines: number; counted: number }[];
}

// An article to count: from a scan (qty: pack units or the label weight) or from the search.
export interface CountProduct {
  product_id: number;
  name: string;
  name_ar: string | null;
  uom: string | null;
  by_weight: boolean | number;
  qty?: number;
  weighed?: boolean;
  track_lots: boolean;
  // Followed by serial number: counted by scanning each serial; `serial` is set when one was scanned.
  track_serials?: boolean;
  serial?: string;
  lots: { lot_id: number; code: string; expiry: string | null }[];
  counted: { lot_id: number; counted: number | null; recount: number }[];
}

export interface FoundProduct {
  product_id: number;
  name: string;
  name_ar: string | null;
  uom: string | null;
  by_weight: number;
  track_lots: number;
  barcode: string | null;
}

export interface Zones {
  aisles: { zone: string; products: number }[];
  shelves: { shelf: string; products: number }[];
}

export interface ShelfRow {
  product_id: number;
  name: string;
  name_ar: string | null;
  category: string | null;
  category_ar: string | null;
  shelf: string | null;
  last_counted: string | null;
  barcode: string | null;
}

export interface CountInput {
  product_id: number;
  qty: number;
  mode: "add" | "set";
  lot_id?: number | null;
  lot_code?: string | null;
  expiry?: string | null;
  device?: string | null;
  zone?: string | null;
}

export interface Lot {
  lot_id: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  code: string;
  expiry: string | null;
  qty: number | null; // null while a blind count hides it
  days_left: number | null;
  level: "expired" | "d3" | "d7" | "ok";
}

export interface OrderLine {
  product_id: number;
  name: string;
  name_ar: string | null;
  barcode: string | null;
  qty: number;
  min_qty: number;
  max_qty: number;
  cost_price: number;
  suggest: number;
}

export interface Valuation {
  stores: { store_id: number; name: string; products: number; value: number }[];
  transit: number;
  total: number;
}

export interface MoveRow {
  id: number;
  date: string;
  location: string;
  qty: number;
  unit_cost: number | null;
  reason: string;
  ref: string | null;
  lot_code: string | null;
  user_name: string | null;
  balance: number | null;
  blind?: boolean;
}

export interface Named {
  id: number;
  name: string;
  name_ar?: string | null;
}

// A lot close to its expiry date; window: the days of its category. Prices per unit (per kg when weighed).
export interface MarkdownLot {
  lot_id: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  code: string;
  expiry: string;
  qty: number | null;
  days_left: number;
  window: number;
  category: string | null;
  category_ar: string | null;
  uom: "unit" | "kg" | "l" | null;
  by_weight: number | null;
  cost_price: number;
  list_price: number;
  markdown_price: number | null;
  markdown_pct: number | null;
  markdown_date: string | null;
}

export interface MarkdownSettings {
  days: number;
  categories: { category_id: number; name: string; name_ar: string | null; parent_id: number | null; days: number | null }[];
}

export type MarkdownLabel = LabelData & { lot_id: number; lot_code: string; expiry: string | null; markdown_pct: number | null };

export interface TransformLine {
  product_id: number;
  qty: number;
  weight?: number | null;
  coef?: number | null;
  expiry?: string | null;
}

export interface TransformPlanLine {
  product_id: number;
  name: string;
  name_ar: string | null;
  uom: string;
  qty: number;
  weight: number;
  coef: number;
  unit_cost: number;
  total_cost: number;
  waste_qty: number;
  share: number;
}

export interface TransformPlan {
  inputs: TransformPlanLine[];
  outputs: TransformPlanLine[];
  input_weight: number;
  output_weight: number;
  waste_weight: number;
  yield_pct: number;
  input_cost: number;
  waste_value: number;
}

export interface TransformHead {
  id: number;
  date: string;
  input_weight: number;
  output_weight: number;
  waste_weight: number;
  input_cost: number;
  waste_value: number;
  note: string | null;
  template: string | null;
  user_name: string | null;
  inputs: string | null;
  outputs: number;
}

export interface TransformDoc extends Omit<TransformHead, "inputs" | "outputs"> {
  lines: {
    kind: "in" | "out";
    product_id: number;
    name: string;
    name_ar: string | null;
    uom: string | null;
    qty: number;
    weight: number;
    coef: number | null;
    unit_cost: number;
    total_cost: number;
    waste_qty: number;
    lot_code: string | null;
    expiry: string | null;
  }[];
}

export interface TransformTemplateLine {
  kind: "in" | "out";
  product_id: number;
  name?: string;
  name_ar?: string | null;
  uom?: string | null;
  sale_price?: number;
  track_lots?: number;
  qty: number;
  weight: number | null;
  yield_pct: number | null;
  coef: number | null;
}

export interface TransformTemplate {
  id: number;
  name: string;
  note: string | null;
  lines: TransformTemplateLine[];
}

export interface LossRow {
  value: number;
  sales: number;
}

export interface Losses {
  total: number;
  sales: number;
  by_reason: { reason: string; value: number; moves: number }[];
  by_category: (LossRow & { category_id: number | null; name: string | null; name_ar: string | null })[];
  by_product: (LossRow & {
    product_id: number;
    name: string;
    name_ar: string | null;
    category: string | null;
    category_ar: string | null;
    uom: string | null;
    qty: number;
    reasons: Record<string, number>;
  })[];
  by_month: (LossRow & { month: string })[];
  company: Company;
  scope: Scope;
}

export const stockApi = {
  stores: () => call<Named[]>("stock_stores"),
  categories: () => call<Named[]>("stock_categories"),
  // seasonId: 0 = articles without a season (collection), null = all.
  levels: (query: string, filter: LevelFilter = "", storeId: number | null = null, seasonId: number | null = null) =>
    call<StockLevel[]>("stock_levels", { query, filter, store_id: storeId, season_id: seasonId }),
  history: (productId: number, storeId: number | null) =>
    call<MoveRow[]>("stock_history", { product_id: productId, store_id: storeId }),
  valuation: () => call<Valuation>("stock_valuation"),

  receipts: () => call<ReceiptHead[]>("receipt_list"),
  receipt: (id: number) => call<Receipt>("receipt_get", { id }),
  saveReceipt: (receipt: Partial<ReceiptFooter> & {
    id: number | null;
    supplier_id?: number | null;
    supplier: string | null;
    reference: string | null;
    invoice_number?: string | null;
    invoice_date?: string | null;
    lines: {
      product_id: number;
      qty: number;
      unit_cost: number;
      lot_code: string | null;
      expiry: string | null;
      order_line_id?: number | null;
      sale_price?: number | null;
      price?: number;
      discount?: number;
      free_qty?: number;
      tva_rate?: number;
      packs?: number | null;
      pack_size?: number | null;
    }[];
  }) => call<number>("receipt_save", { receipt }),
  receiptScan: (id: number, code: string) => call<Scan>("receipt_scan", { id, code }),
  receiptAdd: (id: number, productId: number) => call<void>("receipt_add", { id, product_id: productId }),
  validateReceipt: (id: number, pay: ReceiptPay | null = null, acceptGap = false) =>
    call<number>("receipt_validate", { id, pay, accept_gap: acceptGap }),
  attachments: (receiptId: number) => call<Attachment[]>("receipt_attachments", { receipt_id: receiptId }),
  attachment: (id: number) => call<{ id: number; name: string; mime: string; data: string }>("receipt_attachment_get", { id }),
  attach: (receiptId: number, name: string, data: string) => call<number>("receipt_attachment_add", { receipt_id: receiptId, name, data }),
  removeAttachment: (id: number) => call<void>("receipt_attachment_remove", { id }),
  cancelReceipt: (id: number) => call<void>("receipt_cancel", { id }),
  // serials: the codes sent back, for the lines of articles followed by serial number.
  returnToSupplier: (id: number, lines: { line_id: number; qty: number }[], serials: string[] = []) =>
    call<void>("receipt_return", { id, lines, serials }),

  adjust: (productId: number, qty: number, reason: AdjustReason, lotId: number | null = null, serials: string[] | null = null) =>
    call<void>("stock_adjust", { product_id: productId, qty, reason, lot_id: lotId, serials }),
  adjustments: () => call<Adjustment[]>("adjustment_list"),

  lots: () => call<Lot[]>("lots_list"),
  markdowns: () => call<MarkdownLot[]>("markdown_list"),
  setMarkdown: (lotId: number, price: number | null, pct: number | null) => call<number>("markdown_set", { lot_id: lotId, price, pct }),
  clearMarkdown: (lotId: number) => call<void>("markdown_clear", { lot_id: lotId }),
  markdownLabels: (lotIds: number[]) => call<MarkdownLabel[]>("markdown_labels", { lot_ids: lotIds }),
  markdownSettings: () => call<MarkdownSettings>("markdown_settings"),
  saveMarkdownSettings: (days: number, categories: { category_id: number; days: number }[]) =>
    call<void>("markdown_settings_save", { days, categories }),

  transformTemplates: () => call<TransformTemplate[]>("transform_templates"),
  saveTransformTemplate: (template: { id: number | null; name: string; note: string | null; lines: TransformTemplateLine[] }) =>
    call<number>("transform_template_save", { template }),
  deleteTransformTemplate: (id: number) => call<void>("transform_template_delete", { id }),
  previewTransform: (transform: { template_id: number | null; inputs: TransformLine[]; outputs: TransformLine[] }) =>
    call<TransformPlan>("transform_preview", { transform }),
  validateTransform: (transform: { template_id: number | null; note: string | null; inputs: TransformLine[]; outputs: TransformLine[] }) =>
    call<number>("transform_validate", { transform }),
  transforms: () => call<TransformHead[]>("transform_list"),
  transform: (id: number) => call<TransformDoc>("transform_get", { id }),

  // The "Pertes" report (Reports section); needs report.sales.
  losses: (filter: Filter) => call<Losses>("rep_losses", { filter }),
  removeExpired: () => call<number>("lots_remove_expired"),

  transfers: () => call<TransferHead[]>("transfer_list"),
  transfer: (id: number) => call<Transfer>("transfer_get", { id }),
  saveTransfer: (transfer: {
    id: number | null;
    to_store_id: number;
    note: string | null;
    lines: { product_id: number; qty: number; serials?: string[] }[];
  }) => call<number>("transfer_save", { transfer }),
  sendTransfer: (id: number) => call<void>("transfer_send", { id }),
  receiveTransfer: (id: number) => call<void>("transfer_receive", { id }),
  cancelTransfer: (id: number) => call<void>("transfer_cancel", { id }),

  inventories: () => call<InventoryHead[]>("inventory_list"),
  inventory: (id: number) => call<Inventory>("inventory_get", { id }),
  createInventory: (inventory: InventoryInput) => call<number>("inventory_create", { inventory }),
  rotatingPreview: (n: number, by: RotatingBy) =>
    call<{ product_id: number; name: string; name_ar: string | null; last_counted: string | null }[]>("inventory_rotating", { n, by }),
  count: (id: number, c: CountInput) =>
    call<{ entry_id: number; product_id: number; lot_id: number; counted: number | null; outside: boolean; shelf: string | null }>("inventory_count", { id, ...c }),
  inventoryScan: (id: number, code: string, device: string | null = null, zone: string | null = null) =>
    call<Scan>("inventory_scan", { id, code, device, zone }),
  countLookup: (id: number, code: string) => call<CountProduct>("inventory_lookup", { id, code }),
  countProduct: (id: number, productId: number) => call<CountProduct>("inventory_product", { id, product_id: productId }),
  countFind: (query: string) => call<FoundProduct[]>("inventory_find", { query }),
  countScreen: (id: number) => call<CountScreen>("inventory_screen", { id }),
  undoCount: (id: number) => call<{ product_id: number; qty: number; counted: number | null }>("inventory_undo", { id }),
  entries: (id: number, productId: number, lotId: number) =>
    call<CountEntry[]>("inventory_entries", { id, product_id: productId, lot_id: lotId }),
  recount: (id: number, lines: { product_id: number; lot_id: number }[]) => call<number>("inventory_recount", { id, lines }),
  validateInventory: (id: number, notCounted: NotCounted) => call<number>("inventory_validate", { id, not_counted: notCounted }),
  cancelInventory: (id: number) => call<void>("inventory_cancel", { id }),

  zones: () => call<Zones>("stock_zones"),
  brands: () => call<Named[]>("stock_brands"),
  shelves: (query: string, categoryId: number | null, zone: string) =>
    call<ShelfRow[]>("shelf_list", { query, category_id: categoryId, zone }),
  saveShelf: (productIds: number[], shelf: string | null) => call<number>("shelf_save", { product_ids: productIds, shelf }),
  productShelf: (productId: number) => call<{ shelf: string | null; last_counted: string | null }>("product_shelf", { product_id: productId }),

  toOrder: () => call<OrderLine[]>("reorder_list"),
  saveReorder: (productId: number, min: number, max: number) =>
    call<void>("reorder_save", { product_id: productId, min_qty: min, max_qty: max }),
};
