import { FormEvent, useEffect, useRef, useState } from "react";
import { tillApi } from "../../api/till";
import { money, useT } from "../../i18n";
import { Modal } from "./common";

export interface WeighItem {
  product_id: number;
  name: string;
  name_ar: string | null;
}

const KEYS = ["7", "8", "9", "4", "5", "6", "1", "2", "3", ",", "0", "⌫"];

const parseKg = (v: string) => Number(v.replace(/\s/g, "").replace(",", "."));

// Article sold by weight without a scale label: the cashier types the weight; price per kg × weight shows live.
export default function Weigh({
  item,
  initial,
  customerId,
  onDone,
  onClose,
}: {
  item: WeighItem;
  initial?: number;
  customerId: number | null;
  onDone: (kg: number) => void;
  onClose: () => void;
}) {
  const { t, err, lang } = useT();
  const [value, setValue] = useState(initial ? String(initial).replace(".", ",") : "");
  const [perKg, setPerKg] = useState<number | null>(null);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    input.current?.select();
    tillApi.quote([{ product_id: item.product_id, qty: 1 }], customerId, 0).then(
      (q) => setPerKg(q.lines[0]?.unit_price ?? null),
      (e) => setError(err(e)),
    );
  }, [item.product_id, customerId]);

  const kg = parseKg(value);
  const valid = value.trim() !== "" && Number.isFinite(kg) && kg > 0 && kg < 1000;
  const rounded = valid ? Math.round(kg * 1000) / 1000 : 0;

  function submit(e: FormEvent) {
    e.preventDefault();
    if (valid) onDone(rounded);
    else setError(t("err_bad_qty"));
  }

  function press(k: string) {
    setError("");
    if (k === "⌫") return setValue((v) => v.slice(0, -1));
    if (k === "," && value.includes(",")) return;
    const next = value + k;
    if (/,\d{4}$/.test(next)) return;
    setValue(next);
    input.current?.focus();
  }

  return (
    <Modal title={t("till_weight_title")} onClose={onClose}>
      <form className="weigh" onSubmit={submit}>
        <p className="weigh-name">{(lang === "ar" && item.name_ar) || item.name}</p>
        <label>
          {t("till_weight_kg")}
          <span className="weigh-input">
            <input
              ref={input}
              inputMode="decimal"
              autoComplete="off"
              dir="ltr"
              placeholder="0,000"
              value={value}
              onChange={(e) => (setValue(e.target.value.replace(/[^\d.,]/g, "").replace(".", ",")), setError(""))}
            />
            <span>kg</span>
          </span>
        </label>
        <p className="muted small">{t("till_weight_hint")}</p>
        <div className="weigh-keys" dir="ltr">
          {KEYS.map((k) => (
            <button key={k} type="button" onClick={() => press(k)} aria-label={k === "⌫" ? "⌫" : undefined}>
              {k}
            </button>
          ))}
        </div>
        <div className="weigh-figures">
          <span>
            <small>{t("till_price_kg")}</small>
            <strong>{perKg === null ? "…" : money(perKg)}</strong>
          </span>
          <span className="times">×</span>
          <span>
            <small>{t("till_weight_kg")}</small>
            <strong dir="ltr">{valid ? rounded.toLocaleString("fr-FR", { minimumFractionDigits: 3 }) : "—"}</strong>
          </span>
          <span className="weigh-total">
            <small>{t("till_weight_total")}</small>
            <strong>{perKg !== null && valid ? money(Math.round(perKg * rounded)) : "—"}</strong>
          </span>
        </div>
        {error && <p className="msg error" role="alert">{error}</p>}
        <button className="primary big" type="submit" disabled={!valid}>
          {t("till_ok")}
        </button>
      </form>
    </Modal>
  );
}
