import { FormEvent, useEffect, useState } from "react";
import { tillApi, TillSettings as Data } from "../../api/till";
import { Key, money, toCentimes, useT } from "../../i18n";

type Field = keyof Data;

const STAMP: { key: Field; label: Key }[] = [
  { key: "stamp_free_up_to", label: "adm_stamp_free" },
  { key: "stamp_step", label: "adm_stamp_step" },
  { key: "stamp_min", label: "adm_stamp_min" },
  { key: "stamp_limit_1", label: "adm_stamp_limit_1" },
  { key: "stamp_rate_1", label: "adm_stamp_rate_1" },
  { key: "stamp_limit_2", label: "adm_stamp_limit_2" },
  { key: "stamp_rate_2", label: "adm_stamp_rate_2" },
  { key: "stamp_rate_3", label: "adm_stamp_rate_3" },
];

const da = (c: number) => String(c / 100).replace(".", ",");

// Same rule as the till (till.rs stamp_duty), to show the effect before saving.
function stampDuty(s: Data, cash: number) {
  if (cash <= s.stamp_free_up_to) return 0;
  const step = Math.max(1, s.stamp_step);
  const rate = cash <= s.stamp_limit_1 ? s.stamp_rate_1 : cash <= s.stamp_limit_2 ? s.stamp_rate_2 : s.stamp_rate_3;
  return Math.max(Math.ceil(cash / step) * rate, s.stamp_min);
}

// Administration › Till and stamp duty: stamp duty brackets and the cash gap accepted at closing.
export default function TillSettings() {
  const { t, err } = useT();
  const [form, setForm] = useState<Record<Field, string> | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");

  useEffect(() => {
    tillApi.settings().then(
      (s) => setForm(Object.fromEntries(Object.entries(s).map(([k, v]) => [k, da(v)])) as Record<Field, string>),
      (x) => setError(err(x)),
    );
  }, []);

  if (!form) return error ? <p className="msg error">{error}</p> : null;
  const values = Object.fromEntries(Object.entries(form).map(([k, v]) => [k, toCentimes(v)])) as unknown as Data;
  const set = (k: Field, v: string) => {
    setOk("");
    setForm({ ...form, [k]: v });
  };
  const input = (f: { key: Field; label: Key }) => (
    <label key={f.key}>
      {t(f.label)}
      <input inputMode="decimal" required value={form[f.key]} onChange={(e) => set(f.key, e.target.value)} />
    </label>
  );

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      await tillApi.saveSettings(values);
      setError("");
      setOk(t("adm_saved"));
    } catch (x) {
      setOk("");
      setError(err(x));
    }
  }

  const examples = [36_000, 236_600, 4_500_000].map((c) => (
    <bdi key={c} dir="ltr" className="nowrap">{money(c)} → {money(stampDuty(values, c))}</bdi>
  ));
  return (
    <>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      <form className="card form till-settings" onSubmit={submit}>
        <p className="help">{t("adm_till_help")}</p>
        <fieldset>
          <legend>{t("adm_stamp_title")}</legend>
          {STAMP.map(input)}
          <p className="hint">{t("adm_stamp_examples")} {examples.flatMap((e, i) => (i ? [" ; ", e] : [e]))}</p>
        </fieldset>
        <fieldset>
          <legend>{t("adm_gap_title")}</legend>
          {input({ key: "cash_gap_threshold", label: "adm_gap_threshold" })}
          <p className="hint">{t("adm_gap_hint")}</p>
        </fieldset>
        <div className="form-actions">
          <button type="submit" className="primary">{t("save")}</button>
        </div>
      </form>
    </>
  );
}
