import { ReactNode, useEffect } from "react";
import { CustomerKind, CustomerRow, EntryKind, LoyaltyKind, PaymentMethod, PromoKind, Promotion } from "../../api/customers";
import { Key, Lang, money, useT } from "../../i18n";

export const READ = ["pos.sell", "customer.create", "customer.edit", "customer.payment", "report.sales"];
export const CREDIT = ["customer.edit", "customer.payment", "report.sales"];

export const kindKey = (k: CustomerKind) => `cli_kind_${k}` as Key;
export const entryKey = (k: EntryKind) => `cli_entry_${k}` as Key;
export const loyaltyKey = (k: LoyaltyKind) => `cli_points_${k}` as Key;
export const methodKey = (m: PaymentMethod | string) => `cli_method_${m}` as Key;
export const promoKindKey = (k: PromoKind) => `cli_promo_kind_${k}` as Key;

// "2026-12-11 10:05:00" → 11/12/2026 (10:05 with the time), the same in French and Arabic, kept left to right.
export function dateText(_lang: Lang, d: string | null | undefined, withTime = false) {
  if (!d) return "";
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/.exec(d);
  if (!m) return d;
  return `\u2066${m[3]}/${m[2]}/${m[1]}${withTime && m[4] ? ` ${m[4]}:${m[5]}` : ""}\u2069`;
}

export const todayIso = () => new Date().toLocaleDateString("sv-SE");
export const monthStartIso = () => todayIso().slice(0, 8) + "01";

// What the customer owes (red) or has paid in advance (green, "avance").
export function Balance({ value, strong }: { value: number; strong?: boolean }) {
  const { t } = useT();
  const text = value < 0 ? `${money(-value)} ${t("cli_advance_short")}` : money(value);
  const cls = value > 0 ? "cli-debt" : value < 0 ? "cli-advance" : "muted";
  return strong ? <strong className={cls}>{text}</strong> : <span className={cls}>{text}</span>;
}

export function KindBadge({ kind }: { kind: CustomerKind }) {
  const { t } = useT();
  if (kind === "person") return null;
  return <span className={`badge ${kind === "company" ? "ok" : "warn"}`}>{t(kindKey(kind))}</span>;
}

export function creditText(t: ReturnType<typeof useT>["t"], c: Pick<CustomerRow, "credit_allowed" | "credit_limit">) {
  if (!c.credit_allowed) return t("cli_credit_no");
  return c.credit_limit > 0 ? money(c.credit_limit) : t("cli_no_limit");
}

// Short French/Arabic text of a promotion: "−12,5 %", "2 + 1 offert", "3 pour 500,00 DA".
export function promoText(t: ReturnType<typeof useT>["t"], p: Pick<Promotion, "kind" | "value" | "buy_qty" | "free_qty" | "bundle_qty">) {
  switch (p.kind) {
    case "percent":
      return `− ${(p.value / 100).toLocaleString("fr-FR")} %`;
    case "amount":
      return t("cli_promo_amount_text", { x: money(p.value) });
    case "buy_get":
      return t("cli_promo_buy_get_text", { n: p.buy_qty, m: p.free_qty });
    default:
      return t("cli_promo_bundle_text", { n: p.bundle_qty, x: money(p.value) });
  }
}

export const DAYS = ["1", "2", "3", "4", "5", "6", "7"] as const;
export const dayKey = (d: string) => `cli_day_${d}` as Key;

export function Modal({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  const { t } = useT();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (e.preventDefault(), onClose());
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label={title}>
      <div className={`modal cli-modal${wide ? " wide" : ""}`}>
        <div className="cli-modal-head">
          <h2>{title}</h2>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t("cancel")}>
            ✕
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function Kpi({ label, children, tone }: { label: string; children: ReactNode; tone?: "danger" | "warn" | "ok" }) {
  return (
    <div className={`card cli-kpi${tone ? ` ${tone}` : ""}`}>
      <span className="muted">{label}</span>
      <strong>{children}</strong>
    </div>
  );
}
