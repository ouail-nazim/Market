import { FormEvent, useEffect, useState } from "react";
import { ACCESSORIES, SavDetail, SavDevice, SavInput, SavMethod, savApi } from "../../api/sav";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { accKey, centimes, dateText, dinars, PayFields, todayIso } from "./common";
import { printSav } from "./print";

const EMPTY: SavInput = {
  id: null, customer_id: null, customer_name: null, customer_phone: null, device: null, imei: null, problem: "",
  accessories: [], condition: null, unlock_code: null, estimate: 0, promised: null, technician_id: null, diagnosis: null,
  labour: 0, warranty: null, note: null,
};

const known = (a: string) => (ACCESSORIES as readonly string[]).includes(a);

// Reception of a device (new ticket) or change of an open one.
export default function Form({ id, onBack, onSaved }: { id: number | null; onBack: () => void; onSaved: (id: number) => void }) {
  const { t, err, lang } = useT();
  const { me } = useAuth();
  const [f, setF] = useState<SavInput>(EMPTY);
  const [detail, setDetail] = useState<SavDetail | null>(null);
  const [customerLabel, setCustomerLabel] = useState<string | null>(null);
  const [mode, setMode] = useState<"existing" | "new">("existing");
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ id: number; name: string; phone: string | null }[]>([]);
  const [device, setDevice] = useState<SavDevice | null | undefined>(undefined);
  const [other, setOther] = useState("");
  const [estimate, setEstimate] = useState("");
  const [labour, setLabour] = useState("");
  const [deposit, setDeposit] = useState("");
  const [method, setMethod] = useState<SavMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [techs, setTechs] = useState<{ id: number; name: string }[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const set = (p: Partial<SavInput>) => setF({ ...f, ...p });

  useEffect(() => {
    savApi.technicians().then(setTechs, () => {});
    if (id === null) return;
    savApi.get(id).then((d) => {
      setDetail(d);
      setF({
        id: d.id, customer_id: d.customer_id, customer_name: d.customer_id ? null : d.customer_name,
        customer_phone: d.customer_id ? null : d.customer_phone, device: d.device, imei: d.imei, problem: d.problem,
        accessories: d.accessories.filter(known), condition: d.condition, unlock_code: null, estimate: d.estimate, promised: d.promised,
        technician_id: d.technician_id, diagnosis: d.diagnosis, labour: d.labour, warranty: d.warranty === 1, note: d.note,
      });
      setOther(d.accessories.filter((a) => !known(a)).join(", "));
      setEstimate(dinars(d.estimate));
      setLabour(dinars(d.labour));
      setMode(d.customer_id ? "existing" : "new");
      setCustomerLabel(d.customer_id ? `${d.customer_name}${d.customer_phone ? ` · ${d.customer_phone}` : ""}` : null);
    }, (x) => setError(err(x)));
  }, [id]);

  useEffect(() => {
    if (mode !== "existing" || f.customer_id || query.trim().length < 2) return setFound([]);
    const h = setTimeout(() => savApi.customers(query).then(setFound, () => {}), 200);
    return () => clearTimeout(h);
  }, [query, mode, f.customer_id]);

  async function lookup() {
    const code = (f.imei ?? "").trim();
    if (!code) return;
    try {
      const d = await savApi.device(code);
      setDevice(d);
      if (d) {
        const patch: Partial<SavInput> = { warranty: d.under_warranty === 1 };
        if (!f.device) patch.device = d.product;
        setF((x) => ({ ...x, ...patch }));
      }
    } catch (x) {
      setError(err(x));
    }
  }

  function useBuyer(d: SavDevice) {
    if (!d.customer_id) return;
    setMode("existing");
    set({ customer_id: d.customer_id, customer_name: null, customer_phone: null });
    setCustomerLabel(`${d.customer_name}${d.customer_phone ? ` · ${d.customer_phone}` : ""}`);
  }

  const toggle = (a: string) =>
    set({ accessories: f.accessories.includes(a) ? f.accessories.filter((x) => x !== a) : [...f.accessories, a] });

  async function submit(e: FormEvent) {
    e.preventDefault();
    const [est, lab, dep] = [centimes(estimate), centimes(labour), centimes(deposit)];
    if (est === null || lab === null || dep === null) return setError(err("bad_amount"));
    const extra = other.split(",").map((x) => x.trim()).filter(Boolean);
    setBusy(true);
    try {
      const tid = await savApi.save({ ...f, estimate: est, labour: lab, accessories: [...f.accessories, ...extra] });
      if (!id) {
        if (dep > 0) await savApi.deposit(tid, dep, method, method === "cash" ? till : null);
        printSav(lang, "80", "receipt", await savApi.get(tid)).catch(() => {});
      }
      onSaved(tid);
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  if (id !== null && !detail) return error ? <p className="msg error">{error}</p> : null;
  const ready = f.problem.trim() && (f.customer_id || (f.customer_name?.trim() && f.customer_phone?.trim())) && (f.device?.trim() || f.imei?.trim());

  return (
    <div className="sav-view">
      <div className="toolbar sav-head">
        <button className="ghost" onClick={onBack}>
          ← {detail ? detail.number : t("sav_back_list")}
        </button>
        <h2>{detail ? `${t("sav_edit")} · ${detail.number}` : t("sav_new")}</h2>
      </div>
      {error && <p className="msg error">{error}</p>}
      <form className="card form sav-form" onSubmit={submit}>
        <h3>{t("sav_form_customer")}</h3>
        <div className="sav-wide">
          <div className="segmented" role="tablist">
            <button type="button" className={mode === "existing" ? "active" : ""} onClick={() => setMode("existing")}>
              {t("sav_existing_customer")}
            </button>
            <button type="button" className={mode === "new" ? "active" : ""} onClick={() => (setMode("new"), set({ customer_id: null }), setCustomerLabel(null))}>
              {t("sav_new_customer")}
            </button>
          </div>
        </div>
        {mode === "existing" ? (
          f.customer_id ? (
            <div className="sav-wide sav-picked">
              <strong>{customerLabel}</strong>
              <button type="button" className="ghost" onClick={() => (set({ customer_id: null }), setCustomerLabel(null))}>
                {t("sav_change")}
              </button>
            </div>
          ) : (
            <div className="sav-wide sav-search">
              <input autoFocus={!id} placeholder={t("sav_customer_search")} aria-label={t("sav_customer_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
              {found.length > 0 && (
                <div className="sav-pick">
                  {found.map((c) => (
                    <button type="button" key={c.id} onClick={() => (set({ customer_id: c.id }), setCustomerLabel(`${c.name}${c.phone ? ` · ${c.phone}` : ""}`), setQuery(""))}>
                      <strong>{c.name}</strong>
                      {c.phone && <span className="muted"><bdi dir="ltr">{c.phone}</bdi></span>}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )
        ) : (
          <>
            <label>
              {t("sav_customer_name")}
              <input required value={f.customer_name ?? ""} onChange={(e) => set({ customer_name: e.target.value || null })} />
            </label>
            <label>
              {t("sav_customer_phone")}
              <input required type="tel" inputMode="tel" dir="ltr" value={f.customer_phone ?? ""} onChange={(e) => set({ customer_phone: e.target.value || null })} />
            </label>
          </>
        )}

        <h3>{t("sav_form_device")}</h3>
        <label className="sav-half">
          {t("sav_imei")}
          <span className="sav-inline">
            <input
              dir="ltr"
              value={f.imei ?? ""}
              onChange={(e) => (set({ imei: e.target.value || null }), setDevice(undefined))}
              onBlur={lookup}
              onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), lookup())}
            />
            <button type="button" className="ghost" onClick={lookup} disabled={!f.imei?.trim()}>
              {t("sav_lookup")}
            </button>
          </span>
        </label>
        <label className="sav-half">
          {t("sav_brand_model")}
          <input value={f.device ?? ""} onChange={(e) => set({ device: e.target.value || null })} placeholder="Samsung Galaxy A15" />
        </label>
        <div className="sav-wide">
          {device === undefined && <p className="hint">{t("sav_imei_hint")}</p>}
          {device === null && <p className="msg warn">{t("sav_not_sold_here")}</p>}
          {device && (
            <div className={`sav-device ${device.under_warranty ? "ok" : "warn"}`}>
              <strong>{device.product}</strong>
              <span className={`badge ${device.under_warranty ? "ok" : "warn"}`}>{t(device.under_warranty ? "sav_under_warranty" : "sav_out_of_warranty")}</span>
              {device.sold_at && <span>{t("sav_sold_on", { d: dateText(device.sold_at) })}</span>}
              {device.warranty_until && <span>{t("sav_warranty_until", { d: dateText(device.warranty_until) })}</span>}
              {device.tickets > 0 && <span className="muted">{t("sav_previous_tickets", { n: device.tickets })}</span>}
              {device.customer_id && device.customer_id !== f.customer_id && (
                <button type="button" className="ghost" onClick={() => useBuyer(device)}>
                  {t("sav_use_buyer", { x: device.customer_name ?? "" })}
                </button>
              )}
            </div>
          )}
        </div>
        <label className="sav-wide sav-check">
          <input type="checkbox" checked={!!f.warranty} onChange={(e) => set({ warranty: e.target.checked })} />
          {t("sav_warranty_check")}
        </label>
        <label className="sav-wide">
          {t("sav_problem")}
          <textarea required value={f.problem} onChange={(e) => set({ problem: e.target.value })} />
        </label>
        <div className="sav-wide sav-field">
          <span>{t("sav_accessories")}</span>
          <div className="sav-chips">
            {ACCESSORIES.map((a) => (
              <button type="button" key={a} aria-pressed={f.accessories.includes(a)} className={f.accessories.includes(a) ? "active" : ""} onClick={() => toggle(a)}>
                {f.accessories.includes(a) ? "✓ " : ""}
                {t(accKey(a))}
              </button>
            ))}
            <input className="sav-other" placeholder={t("sav_acc_other")} aria-label={t("sav_acc_other")} value={other} onChange={(e) => setOther(e.target.value)} />
          </div>
        </div>
        <label className="sav-wide">
          {t("sav_condition")}
          <input value={f.condition ?? ""} onChange={(e) => set({ condition: e.target.value || null })} />
        </label>
        <label>
          {t("sav_unlock")}
          <input
            autoComplete="off"
            dir="ltr"
            className="sav-secret"
            placeholder={detail?.has_unlock_code ? t("sav_unlock_replace") : ""}
            value={f.unlock_code ?? ""}
            onChange={(e) => set({ unlock_code: e.target.value || null })}
          />
          <span className="hint">{detail?.has_unlock_code ? `${t("sav_unlock_stored")} · ` : ""}{t("sav_unlock_hint")}</span>
        </label>

        <h3>{t("sav_form_work")}</h3>
        <label>
          {t("sav_estimate")}
          <input inputMode="decimal" value={estimate} onChange={(e) => setEstimate(e.target.value)} placeholder="0" />
        </label>
        <label>
          {t("sav_promised_date")}
          <input type="date" min={id ? undefined : todayIso()} value={f.promised ?? ""} onChange={(e) => set({ promised: e.target.value || null })} />
        </label>
        <label>
          {t("sav_technician")}
          <select value={f.technician_id ?? ""} onChange={(e) => set({ technician_id: e.target.value ? Number(e.target.value) : null })}>
            <option value="">{t("sav_no_technician")}</option>
            {techs.map((u) => (
              <option key={u.id} value={u.id}>
                {u.name}
              </option>
            ))}
          </select>
        </label>
        {id !== null && (
          <>
            <label>
              {t("sav_labour")}
              <input inputMode="decimal" value={labour} onChange={(e) => setLabour(e.target.value)} placeholder="0" />
            </label>
            <label className="sav-wide">
              {t("sav_diagnosis")}
              <textarea value={f.diagnosis ?? ""} onChange={(e) => set({ diagnosis: e.target.value || null })} />
            </label>
          </>
        )}
        <label className="sav-wide">
          {t("sav_note")}
          <input value={f.note ?? ""} onChange={(e) => set({ note: e.target.value || null })} />
        </label>
        {id === null && (
          <>
            <label>
              {t("sav_deposit_now")}
              <input inputMode="decimal" value={deposit} onChange={(e) => setDeposit(e.target.value)} placeholder="0" />
            </label>
            {(centimes(deposit) ?? 0) > 0 && (
              <div className="sav-wide sav-pay">
                <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />
              </div>
            )}
          </>
        )}
        <div className="form-actions">
          <button type="submit" className="primary" disabled={busy || !ready}>
            {id === null ? t("sav_create") : t("save")}
          </button>
          <button type="button" className="ghost" onClick={onBack}>
            {t("cancel")}
          </button>
        </div>
      </form>
    </div>
  );
}
