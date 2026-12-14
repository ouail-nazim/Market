import { useState } from "react";
import { ReceiptSerial } from "../../api/serial";
import { Key, useT } from "../../i18n";

// The serials of one receipt line: scanned one by one on a draft; on a validated receipt, what became of them
// and, when returning goods, which ones go back to the supplier.
export default function ReceiptSerials({
  title,
  qty,
  codes,
  onAdd,
  onRemove,
  returnable,
  picked,
  onPick,
  onClose,
}: {
  title: string;
  qty: number;
  codes: ReceiptSerial[];
  onAdd?: (code: string) => Promise<void>;
  onRemove?: (code: string) => Promise<void>;
  returnable?: boolean;
  picked?: string[];
  onPick?: (codes: string[]) => void;
  onClose: () => void;
}) {
  const { t, err } = useT();
  const [code, setCode] = useState("");
  const [error, setError] = useState("");

  async function run(action: () => Promise<void>) {
    try {
      await action();
      setError("");
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal pur-modal" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()}>
        <h2>{title}</h2>
        <p className={codes.length === qty ? "msg ok" : "hint"}>{t("ser_count", { n: codes.length, qty })}</p>
        {onAdd && (
          <input
            autoFocus
            placeholder={t("ser_scan_here")}
            aria-label={t("ser_code")}
            value={code}
            onChange={(e) => setCode(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Enter" || !code.trim()) return;
              e.preventDefault();
              // Cleared at once: a scanner types the next code before the server answers.
              setCode("");
              run(() => onAdd(code));
            }}
          />
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="table-wrap">
          <table className="table">
            <tbody>
              {codes.map((s) => (
                <tr key={s.code}>
                  <td><strong className="nowrap">{s.code}</strong></td>
                  <td>{s.state && <span className="badge">{t(`ser_state_${s.state}` as Key)}</span>}</td>
                  <td className="actions">
                    {onRemove && (
                      <button className="ghost" aria-label={t("stk_remove")} onClick={() => run(() => onRemove(s.code))}>
                        ×
                      </button>
                    )}
                    {returnable && (s.state === "in_stock" || s.state === "defective") && onPick && (
                      <label>
                        <input
                          type="checkbox"
                          checked={!!picked?.includes(s.code)}
                          onChange={(e) => onPick(e.target.checked ? [...(picked ?? []), s.code] : (picked ?? []).filter((c) => c !== s.code))}
                        />{" "}
                        {t("stk_return_qty")}
                      </label>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="form-actions">
          <button className="primary" onClick={onClose}>{t("till_close")}</button>
        </div>
      </div>
    </div>
  );
}
