import { useEffect, useState } from "react";
import { serialApi } from "../../api/serial";
import { useT } from "../../i18n";
import { Modal } from "./common";

// An article followed by serial number, scanned by its barcode or picked in the search: which unit is sold.
export default function SerialPick({
  name,
  productId,
  taken,
  onPick,
  onClose,
}: {
  name: string;
  productId: number;
  taken: string[];
  onPick: (code: string) => void;
  onClose: () => void;
}) {
  const { t, err } = useT();
  const [list, setList] = useState<{ code: string; received: string | null }[]>([]);
  const [code, setCode] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    serialApi.available(productId).then((l) => setList(l.filter((s) => !taken.includes(s.code))), (x) => setError(err(x)));
  }, [productId]);

  function typed() {
    const c = code.replace(/\s/g, "").toUpperCase();
    if (!c) return;
    if (taken.includes(c)) return setError(t("ser_in_cart"));
    if (!list.some((s) => s.code === c)) return setError(err(`serial_not_available:${c}`));
    onPick(c);
  }

  return (
    <Modal title={`${t("ser_pick_title")} · ${name}`} onClose={onClose}>
      <input
        autoFocus
        className="big-input"
        placeholder={t("ser_scan_here")}
        value={code}
        onChange={(e) => setCode(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), typed())}
      />
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("ser_none_in_stock")}</p>
      ) : (
        <div className="pick-list">
          {list.map((s) => (
            <button key={s.code} onClick={() => onPick(s.code)}>
              <strong>{s.code}</strong>
              {s.received && <small className="muted">{s.received.slice(0, 10)}</small>}
            </button>
          ))}
        </div>
      )}
    </Modal>
  );
}
