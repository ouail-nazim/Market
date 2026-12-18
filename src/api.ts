import { invoke } from "@tauri-apps/api/core";
import pkg from "../package.json";
import type { Branding } from "./theme";

export interface Product {
  id: number | null;
  name: string;
  name_ar: string | null;
  barcode: string | null;
  sale_price: number;
  cost_price: number;
  tva_rate: number;
  stock_qty: number;
  min_qty: number;
}

export interface Customer {
  id: number | null;
  name: string;
  phone: string | null;
  loyalty_card: string | null;
  credit_limit: number;
  balance: number;
  points: number;
}

export type Payment = "cash" | "card" | "credit";

export type PermissionValue = "yes" | "no" | "approval";

export interface Me {
  id: number;
  name: string;
  role_code: string | null;
  role_name: string;
  company_name: string | null;
  store_id: number | null;
  stores: { id: number; name: string }[];
  permissions: Record<string, PermissionValue>;
  post: Post | null;
}

export interface LoginUser {
  id: number;
  name: string;
  role_code: string | null;
  role_name: string;
}

export interface Company {
  name: string;
  legal_form: string | null;
  capital: string | null;
  address: string | null;
  phone: string | null;
  email: string | null;
  rc: string | null;
  nif: string | null;
  nis: string | null;
  ai: string | null;
}

export interface Store {
  id: number | null;
  name: string;
  address: string | null;
  phone: string | null;
  active: boolean;
}

export interface Register {
  id: number | null;
  store_id: number;
  name: string;
  active: boolean;
  posts?: string[]; // posts bound to it (listing only)
}

export interface User {
  id: number;
  name: string;
  login: string | null;
  has_password: boolean;
  has_pin: boolean;
  badge: string | null;
  role_id: number;
  role_code: string | null;
  role_name: string;
  active: boolean;
  locked: boolean;
  store_ids: number[];
}

// password / pin: null keeps the current one.
export interface UserInput {
  id: number | null;
  name: string;
  login: string | null;
  password: string | null;
  pin: string | null;
  badge: string | null;
  role_id: number;
  active: boolean;
  store_ids: number[];
}

export interface Role {
  id: number;
  code: string | null; // admin, manager, cashier, stock for system roles
  name: string;
  system: boolean;
  permissions: Record<string, PermissionValue>;
}

export interface AuditEntry {
  id: number;
  date: string;
  user: string | null;
  store: string | null;
  action: string;
  target: string | null;
  details: string | null; // JSON text
  approved_by: string | null;
}

export interface BackupList {
  database: string;
  folder: string;
  files: { name: string; size: number }[];
}

const inTauri = "__TAURI_INTERNALS__" in window;
const TOKEN_KEY = "session_token";

export type PostKind = "till" | "office" | "phone" | "server";

export interface Post {
  id: string;
  name: string;
  kind: PostKind;
  store_id: number | null;
  register_id: number | null;
  store: { id: number; name: string } | null;
  register: { id: number; name: string } | null;
  has_till: boolean;
}

// Answer of device_hello: the post as the server knows it.
export interface Hello extends Post {
  status: "pending" | "approved" | "revoked";
  pairing_code: string;
  control: boolean;
}

export interface DeviceRow {
  id: string;
  name: string;
  kind: PostKind;
  store_id: number | null;
  store: string | null;
  register_id: number | null;
  register: string | null;
  status: "pending" | "approved" | "revoked";
  pairing_code: string;
  last_seen: string | null;
  last_ip: string | null;
  version: string | null;
  created: string;
  approved_by: string | null;
  approved: string | null;
  online: boolean;
  open_session: string | null; // "Caisse 1 · Karim"
}

// This post's stable id, made once and kept on the device. The desktop app may set id, kind and name
// first (device.configure) from its first-launch screen; a browser guesses phone or till.
const DEVICE_KEY = "device_id";
export const device = {
  id(): string {
    let id = localStorage.getItem(DEVICE_KEY);
    if (!id) {
      const bytes = crypto.getRandomValues(new Uint8Array(16));
      id = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
      localStorage.setItem(DEVICE_KEY, id);
    }
    return id;
  },
  kind(): PostKind {
    const k = localStorage.getItem("device_kind") as PostKind | null;
    if (k) return k;
    const phone = window.matchMedia?.("(pointer: coarse)").matches && Math.min(screen.width, screen.height) < 600;
    return phone ? "phone" : "till";
  },
  name: () => localStorage.getItem("device_name"),
  // The name typed on the pairing screen wins over a default one (`force`: the one typed).
  configure(c: { id?: string; kind?: PostKind; name?: string }, force = false) {
    if (c.id) localStorage.setItem(DEVICE_KEY, c.id);
    if (c.kind) localStorage.setItem("device_kind", c.kind);
    if (c.name && (force || !localStorage.getItem("device_name"))) localStorage.setItem("device_name", c.name);
  },
};
export const APP_VERSION: string = pkg.version;

export const session = {
  get: () => localStorage.getItem(TOKEN_KEY),
  set: (token: string) => localStorage.setItem(TOKEN_KEY, token),
  clear: () => localStorage.removeItem(TOKEN_KEY),
};

// The app registers how to ask a manager's PIN, and what to do when the session ends.
type ApprovalAsk = (action: string) => Promise<string | null>;
let askApproval: ApprovalAsk = async () => null;
let onSessionEnd = () => {};
export function setApprovalHandler(fn: ApprovalAsk) {
  askApproval = fn;
}
export function setSessionEndHandler(fn: () => void) {
  onSessionEnd = fn;
}

// A post refused by the server (not approved yet, revoked, forgotten) goes back to the pairing screen.
let onDeviceRefused = () => {};
export function setDeviceRefusedHandler(fn: () => void) {
  onDeviceRefused = fn;
}

async function raw<T>(cmd: string, plain: Record<string, unknown>): Promise<T> {
  const token = session.get();
  const args = { ...plain, _device: device.id() };
  if (inTauri) return invoke<T>("call", { cmd, args, token });
  let res: Response, data;
  try {
    res = await fetch(`/api/${cmd}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", ...(token ? { Authorization: `Bearer ${token}` } : {}) },
      body: JSON.stringify(args),
    });
    data = await res.json();
  } catch {
    throw "server_unreachable";
  }
  if (!res.ok) throw data.error;
  return data as T;
}

// Desktop: Tauri command. Browser: the local HTTP server (`npm run server`).
// An action that needs a manager asks for their PIN, then is sent again with the approval.
export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    return await raw<T>(cmd, args);
  } catch (e) {
    const code = String(e);
    if (code === "unauthenticated") {
      session.clear();
      onSessionEnd();
    }
    if (code === "device_pending" || code === "device_unknown" || code === "device_revoked") {
      session.clear();
      onDeviceRefused();
    }
    if (code.startsWith("approval_required:")) {
      const approval = await askApproval(code.slice("approval_required:".length));
      if (approval) return raw<T>(cmd, { ...args, approval });
      throw "approval_cancelled";
    }
    throw e;
  }
}

export const api = {
  // setup and session
  setupStatus: () => call<{ needs_setup: boolean }>("setup_status"),
  setup: (setup: {
    company_name: string;
    store_name: string;
    admin_name: string;
    login: string;
    password: string;
    pin: string;
  }, demo = false, serverName?: string) => call<{ token: string; demo_error?: string }>("setup", { setup, demo, server_name: serverName }),
  loginUsers: () => call<LoginUser[]>("login_users"),
  branding: () => call<Branding>("shop_branding"),
  saveBranding: (branding: Branding) => call<Branding>("save_shop_branding", { branding }),
  changeMySecret: (kind: "password" | "pin", old: string, secret: string) =>
    call<void>("change_my_secret", { kind, old, new: secret }),
  resetUserSecret: (userId: number, password: string | null, pin: string | null) =>
    call<void>("reset_user_secret", { user_id: userId, password, pin }),
  loginPin: (userId: number, pin: string) => call<{ token: string }>("login_pin", { user_id: userId, pin }),
  loginPassword: (login: string, password: string) =>
    call<{ token: string }>("login_password", { login, password }),
  me: () => call<Me>("me"),
  logout: () => call<void>("logout"),
  switchStore: (storeId: number) => call<Me>("switch_store", { store_id: storeId }),
  approve: (action: string, pin: string) =>
    raw<{ approval: string; approver: string }>("approve", { action, pin }),

  // catalogue, stock, customers, sales
  searchProducts: (query: string) => call<Product[]>("search_products", { query }),
  productByBarcode: (barcode: string) => call<Product | null>("product_by_barcode", { barcode }),
  saveProduct: (product: Product) => call<number>("save_product", { product }),
  adjustStock: (productId: number, qty: number, reason: string) =>
    call<void>("adjust_stock", { product_id: productId, qty, reason }),
  listCustomers: (query: string) => call<Customer[]>("list_customers", { query }),
  saveCustomer: (customer: Customer) => call<number>("save_customer", { customer }),
  customerPayment: (customerId: number, amount: number) =>
    call<void>("customer_payment", { customer_id: customerId, amount }),
  createSale: (sale: { lines: { product_id: number; qty: number }[]; customer_id: number | null; payment: Payment }) =>
    call<number>("create_sale", { sale }),
  seedDemo: () => call<void>("seed_demo"),

  // administration
  getCompany: () => call<Company>("get_company"),
  saveCompany: (company: Company) => call<void>("save_company", { company }),
  listStores: () => call<Store[]>("list_stores"),
  saveStore: (store: Store) => call<number>("save_store", { store }),
  listRegisters: () => call<Register[]>("list_registers"),
  saveRegister: (register: Register) => call<number>("save_register", { register }),
  listUsers: () => call<User[]>("list_users"),
  saveUser: (user: UserInput) => call<number>("save_user", { user }),
  listRoles: () => call<{ roles: Role[]; actions: string[] }>("list_roles"),
  saveRole: (role: { id: number | null; name: string; permissions: Record<string, PermissionValue> }) =>
    call<number>("save_role", { role }),
  auditLog: (opts: { limit?: number; offset?: number; action?: string | null; user_id?: number | null; from?: string | null; to?: string | null } = {}) =>
    call<AuditEntry[]>("audit_log", {
      limit: opts.limit ?? 200, offset: opts.offset ?? 0, action: opts.action ?? null, user_id: opts.user_id ?? null,
      from: opts.from ?? null, to: opts.to ?? null,
    }),
  backupList: () => call<BackupList>("backup_list"),
  backupCreate: (folder: string | null) => call<{ file: string; size: number }>("backup_create", { folder }),
  // posts
  deviceHello: (name?: string | null) =>
    raw<Hello>("device_hello", {
      device_id: device.id(), name: name ?? device.name(), kind: device.kind(), version: APP_VERSION,
    }),
  deviceList: () => call<{ devices: DeviceRow[]; control: boolean; auto_accept: boolean }>("device_list"),
  deviceSave: (d: {
    id: string; name: string; kind: PostKind; store_id: number | null; register_id: number | null;
    approve?: boolean; new_register?: string | null;
  }) => call<{ register_id: number | null }>("device_save", { device: d }),
  deviceRevoke: (id: string) => call<void>("device_revoke", { id }),
  deviceForget: (id: string) => call<void>("device_forget", { id }),
  deviceSettings: (s: { control?: boolean; auto_accept?: boolean }) =>
    call<void>("device_settings", { control: s.control ?? null, auto_accept: s.auto_accept ?? null }),
  auditUsers: () => call<{ id: number; name: string }[]>("audit_users"),
};
