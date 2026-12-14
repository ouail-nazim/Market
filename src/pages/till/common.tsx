import { ReactNode, useEffect, useRef, useState } from "react";
import { CashSource, Count, Method, tillApi } from "../../api/till";
import { Key, money, toCentimes, useT } from "../../i18n";

export const methodKey = (m: Method) => `till_method_${m}` as Key;

// Articles of a ticket: the quantity of each piece line, 1 for a weighed line (till.rs `units` does the same).
export const articleCount = (lines: { qty: number; by_weight?: boolean; uom?: string }[]) =>
  lines.reduce((n, l) => n + (l.by_weight || (l.uom && l.uom !== "unit") || !Number.isInteger(l.qty) ? 1 : l.qty), 0);

// Where cash paid at the office goes: the safe or the bank (null), or the drawer of an open till of
// this store (its session), recorded there as a cash-in. Same choice as the supplier payment.
export function CashDestination({ value, onChange }: { value: number | null; onChange: (session: number | null) => void }) {
  const { t } = useT();
  const [tills, setTills] = useState<CashSource[]>([]);
  useEffect(() => {
    tillApi.customerPaymentTills().then(setTills, () => {});
  }, []);
  return (
    <div className="till-cash-dest">
      <span>{t("till_cash_goes_to")}</span>
      {tills.length === 0 ? (
        <span className="muted">{t("till_no_open_till")}</span>
      ) : (
        <div className="segmented">
          <button type="button" className={value === null ? "active" : ""} onClick={() => onChange(null)}>
            {t("till_to_safe")}
          </button>
          {tills.map((x) => (
            <button key={x.session_id} type="button" className={x.session_id === value ? "active" : ""} onClick={() => onChange(x.session_id)}>
              {t("till_to_till", { register: x.register, user: x.user_name, x: money(x.cash) })}
            </button>
          ))}
        </div>
      )}
      {value !== null && <p className="msg warn">{t("till_cash_in_hint")}</p>}
    </div>
  );
}

export function Modal({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (e.preventDefault(), onClose());
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true">
      <div className={`card modal till-modal${wide ? " wide" : ""}`}>
        <div className="till-modal-head">
          <h2>{title}</h2>
          <button type="button" className="ghost" onClick={onClose} aria-label="Esc">
            ✕
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

// One number typed in dinars (or a plain quantity); Enter confirms.
export function AmountDialog({
  title,
  initial = "",
  plain,
  validate,
  onDone,
  onClose,
}: {
  title: string;
  initial?: string;
  plain?: boolean;
  // Returns an error text shown in the dialog, or null when the value is fine.
  validate?: (value: number) => string | null;
  onDone: (value: number) => void;
  onClose: () => void;
}) {
  const { t } = useT();
  const [value, setValue] = useState(initial);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  const parsed = plain ? Number(value.replace(",", ".")) : toCentimes(value);
  return (
    <Modal title={title} onClose={onClose}>
      <form
        className="till-amount"
        onSubmit={(e) => {
          e.preventDefault();
          if (!Number.isFinite(parsed) || value.trim() === "") return;
          const problem = validate?.(parsed);
          if (problem) return setError(problem);
          onDone(parsed);
        }}
      >
        <input ref={input} className="big-input" inputMode="decimal" value={value} onChange={(e) => (setValue(e.target.value), setError(""))} />
        {error && <p className="msg error" role="alert">{error}</p>}
        <button className="primary big" type="submit">
          {t("till_ok")}
        </button>
      </form>
    </Modal>
  );
}

const NOTES = new Set([200000, 100000, 50000]);

// Counting by notes and coins; 200 DA exists as both, counted together.
// Enter goes to the next denomination, and confirms on the last one.
export function CashCount({
  denominations,
  counts,
  onChange,
  onSubmit,
}: {
  denominations: number[];
  counts: Record<number, number>;
  onChange: (c: Record<number, number>) => void;
  onSubmit?: () => void;
}) {
  const { t } = useT();
  const total = denominations.reduce((s, d) => s + d * (counts[d] || 0), 0);
  return (
    <div className="cash-count">
      {denominations.map((d) => (
        <label key={d} className="cash-count-row">
          <span className="denom">
            {money(d)}
            <small className="muted">{t(d === 20000 ? "till_note_coin" : NOTES.has(d) ? "till_note" : "till_coin")}</small>
          </span>
          <span className="times">×</span>
          <input
            type="number"
            min={0}
            inputMode="numeric"
            value={counts[d] || ""}
            onKeyDown={(e) => {
              if (e.key !== "Enter") return;
              e.preventDefault();
              const all = [...(e.currentTarget.closest(".cash-count")?.querySelectorAll("input") ?? [])];
              const next = all[all.indexOf(e.currentTarget) + 1];
              if (next) next.focus();
              else onSubmit?.();
            }}
            onChange={(e) => onChange({ ...counts, [d]: Math.max(0, Math.floor(Number(e.target.value) || 0)) })}
          />
          <span className="num">{money(d * (counts[d] || 0))}</span>
        </label>
      ))}
      <div className="cash-count-total">
        <span>{t("till_counted")}</span>
        <strong>{money(total)}</strong>
      </div>
    </div>
  );
}

export const toCounts = (c: Record<number, number>): Count[] =>
  Object.entries(c)
    .filter(([, n]) => n > 0)
    .map(([d, n]) => ({ denomination: Number(d), count: n }));
