import { ReactNode, useEffect, useState } from "react";
import { RES_METHODS, ResMethod, reservationApi, ResState, ResTill } from "../../api/reservation";
import { Key, Lang, money, useT } from "../../i18n";

export const stateKey = (s: ResState) => `res_state_${s}` as Key;
export const methodKey = (m: string) => `till_method_${m}` as Key;

const TONE: Record<ResState, string> = { pending: "info", ready: "ok", picked_up: "done", cancelled: "off" };

export function StateBadge({ state, expired }: { state: ResState; expired?: number }) {
  const { t } = useT();
  return (
    <>
      <span className={`badge res-state ${TONE[state]}`}>{t(stateKey(state))}</span>
      {expired === 1 && <span className="badge danger">{t("res_expired")}</span>}
    </>
  );
}

// "2026-12-11 10:05:00" → 11/12/2026 (10:05 with the time), kept left to right in Arabic.
export function dateText(d: string | null | undefined, withTime = false) {
  if (!d) return "";
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/.exec(d);
  if (!m) return d;
  return `⁦${m[3]}/${m[2]}/${m[1]}${withTime && m[4] ? ` ${m[4]}:${m[5]}` : ""}⁩`;
}

export const todayIso = () => new Date().toLocaleDateString("sv-SE");
export const dinars = (c: number | null) => (c ? String(c / 100).replace(".", ",") : "");

// A dinar amount typed by hand: null when it is not a number.
export function centimes(text: string): number | null {
  const v = text.replace(/\s/g, "").replace(",", ".");
  if (!v) return 0;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? Math.round(n * 100) : null;
}

export const qtyText = (q: number) => String(q).replace(".", ",");

// A line: its article (in the screen's language), else the free text typed for an item to order.
export function lineName(lang: Lang, l: { name: string | null; name_ar: string | null; label: string | null }) {
  return (lang === "ar" && l.name_ar ? l.name_ar : l.name) ?? l.label ?? "";
}

export function Modal({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  const { t } = useT();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (e.preventDefault(), onClose());
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label={title}>
      <div className={`modal res-modal${wide ? " wide" : ""}`}>
        <div className="res-modal-head">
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

export function Kpi({ label, children, tone, onClick, active }: {
  label: string;
  children: ReactNode;
  tone?: "danger" | "warn" | "ok";
  onClick?: () => void;
  active?: boolean;
}) {
  return (
    <button type="button" className={`card res-kpi${tone ? ` ${tone}` : ""}${active ? " active" : ""}`} onClick={onClick} disabled={!onClick}>
      <span className="muted">{label}</span>
      <strong>{children}</strong>
    </button>
  );
}

// Drawer that gets (or gives back) cash: an open till of the store (the user's own first), or the safe.
export function TillPicker({ till, onTill, myName }: { till: number | null; onTill: (s: number | null) => void; myName: string }) {
  const { t } = useT();
  const [tills, setTills] = useState<ResTill[] | null>(null);
  useEffect(() => {
    reservationApi.tills().then((l) => {
      setTills(l);
      const mine = l.find((x) => x.user_name === myName) ?? (l.length === 1 ? l[0] : undefined);
      if (mine) onTill(mine.session_id);
    }, () => setTills([]));
  }, []);
  if (!tills) return null;
  return (
    <div className="res-cash">
      <span>{t("res_cash_to")}</span>
      {tills.length === 0 ? (
        <span className="muted">{t("res_no_open_till")}</span>
      ) : (
        <div className="segmented">
          {tills.map((x) => (
            <button key={x.session_id} type="button" className={x.session_id === till ? "active" : ""} onClick={() => onTill(x.session_id)}>
              {t("res_cash_till", { register: x.register, user: x.user_name })} · {money(x.cash)}
            </button>
          ))}
          <button type="button" className={till === null ? "active" : ""} onClick={() => onTill(null)}>
            {t("res_cash_safe")}
          </button>
        </div>
      )}
    </div>
  );
}

export function MethodSelect({ method, onMethod }: { method: ResMethod; onMethod: (m: ResMethod) => void }) {
  const { t } = useT();
  return (
    <label>
      {t("res_method")}
      <select value={method} onChange={(e) => onMethod(e.target.value as ResMethod)}>
        {RES_METHODS.map((m) => (
          <option key={m} value={m}>
            {t(methodKey(m))}
          </option>
        ))}
      </select>
    </label>
  );
}

export function PayFields({ method, onMethod, till, onTill, myName }: {
  method: ResMethod;
  onMethod: (m: ResMethod) => void;
  till: number | null;
  onTill: (s: number | null) => void;
  myName: string;
}) {
  return (
    <>
      <MethodSelect method={method} onMethod={onMethod} />
      {method === "cash" && <TillPicker till={till} onTill={onTill} myName={myName} />}
    </>
  );
}
