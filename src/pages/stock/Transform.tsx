import { useEffect, useState } from "react";
import { stockApi, TransformDoc, TransformHead, TransformLine, TransformPlan, TransformTemplate } from "../../api/stock";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { label, Picked, ProductSearch, qty, toQty, useLabels } from "./common";

type View = "new" | "history" | "templates";

// One line being typed: kg articles weigh their quantity, the others (1 carcass, 50 loaves) need a weight.
interface Draft {
  key: number;
  product_id: number;
  name: string;
  name_ar: string | null;
  uom: string;
  track_lots: boolean;
  qty: string;
  weight: string;
  coef: string;
  expiry: string;
  // Template: % of the input weight expected for this output.
  yield_pct: number | null;
}

let nextKey = 1;
const num = (s: string) => (s.trim() === "" ? null : toQty(s));
const fmt = (n: number, d = 3) => String(Math.round(n * 10 ** d) / 10 ** d).replace(".", ",");
const pctText = (n: number) => `⁦${n.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %⁩`;
const kgText = (n: number) => `⁦${n.toLocaleString("fr-FR", { maximumFractionDigits: 3 })} kg⁩`;
const weightOf = (l: Draft) => (l.uom === "kg" ? num(l.qty) : num(l.weight)) ?? 0;

function fromPicked(p: Picked): Draft {
  return {
    key: nextKey++, product_id: p.product_id, name: p.name, name_ar: p.name_ar, uom: p.uom ?? "unit", track_lots: !!p.track_lots,
    qty: p.uom === "kg" ? "" : "1", weight: "", coef: "", expiry: "", yield_pct: null,
  };
}

function toLine(l: Draft): TransformLine {
  return { product_id: l.product_id, qty: num(l.qty) ?? NaN, weight: l.uom === "kg" ? null : num(l.weight), coef: num(l.coef), expiry: l.expiry || null };
}

export default function Transform() {
  const { t } = useT();
  const { allowed } = useAuth();
  const canEdit = allowed("stock.adjust");
  const [view, setView] = useState<View>(canEdit ? "new" : "history");
  const [template, setTemplate] = useState<TransformTemplate | null>(null);
  const [openId, setOpenId] = useState<number | null>(null);
  const [msg, setMsg] = useState("");

  const tabs: View[] = canEdit ? ["new", "history", "templates"] : ["history", "templates"];
  return (
    <>
      <div className="toolbar">
        <div className="segmented" role="tablist">
          {tabs.map((v) => (
            <button key={v} role="tab" aria-selected={view === v} className={view === v ? "active" : ""}
              onClick={() => (setView(v), setOpenId(null), setMsg(""))}>
              {t(v === "new" ? "tr_new" : v === "history" ? "tr_history" : "tr_templates")}
            </button>
          ))}
        </div>
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {view === "new" && (
        <Editor
          key={template?.id ?? 0}
          template={template}
          onDone={(id, text) => (setMsg(text), setOpenId(id), setView("history"))}
          onTemplate={(text) => setMsg(text)}
        />
      )}
      {view === "history" && (openId ? <Doc id={openId} onBack={() => setOpenId(null)} /> : <History onOpen={setOpenId} />)}
      {view === "templates" && (
        <Templates canEdit={canEdit} onUse={(tpl) => (setTemplate(tpl), setView("new"), setMsg(""))} onMsg={setMsg} />
      )}
    </>
  );
}

function Editor({ template, onDone, onTemplate }: {
  template: TransformTemplate | null;
  onDone: (id: number, text: string) => void;
  onTemplate: (text: string) => void;
}) {
  const { t, err, lang } = useT();
  const [templates, setTemplates] = useState<TransformTemplate[]>([]);
  const [current, setCurrent] = useState<TransformTemplate | null>(template);
  const [inputs, setInputs] = useState<Draft[]>([]);
  const [outputs, setOutputs] = useState<Draft[]>([]);
  const [total, setTotal] = useState("");
  const [note, setNote] = useState("");
  const [plan, setPlan] = useState<TransformPlan | null>(null);
  const [planError, setPlanError] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    stockApi.transformTemplates().then(setTemplates, () => {});
    if (template) load(template);
  }, []);

  function load(tpl: TransformTemplate | null) {
    setCurrent(tpl);
    if (!tpl) return;
    const draft = (l: TransformTemplate["lines"][number]): Draft => ({
      key: nextKey++, product_id: l.product_id, name: l.name ?? "", name_ar: l.name_ar ?? null, uom: l.uom ?? "unit",
      track_lots: !!l.track_lots, qty: l.uom === "kg" ? fmt(l.weight ?? l.qty) : fmt(l.qty), weight: l.weight != null ? fmt(l.weight) : "",
      coef: l.coef != null ? fmt(l.coef, 2) : "", expiry: "", yield_pct: l.yield_pct,
    });
    const ins = tpl.lines.filter((l) => l.kind === "in").map(draft);
    const w = ins.reduce((s, l) => s + weightOf(l), 0);
    setInputs(ins);
    setOutputs(tpl.lines.filter((l) => l.kind === "out").map(draft).map((l) => withYield(l, w)));
    setTotal(w ? fmt(w) : "");
  }

  // The output weight the template expects for an input weight w.
  function withYield(l: Draft, w: number): Draft {
    if (l.yield_pct == null || !w) return l;
    const kg = fmt((w * l.yield_pct) / 100);
    return l.uom === "kg" ? { ...l, qty: kg } : { ...l, weight: kg };
  }

  // The weight typed for the inputs: one input takes it all; outputs follow the yields of the template.
  function applyTotal() {
    const w = toQty(total);
    if (!(w > 0)) return;
    if (inputs.length === 1) {
      const l = inputs[0];
      setInputs([l.uom === "kg" ? { ...l, qty: fmt(w) } : { ...l, weight: fmt(w) }]);
    }
    setOutputs(outputs.map((l) => withYield(l, w)));
  }

  const payload = { template_id: current?.id ?? null, inputs: inputs.map(toLine), outputs: outputs.map(toLine) };
  const key = JSON.stringify(payload);
  useEffect(() => {
    if (!inputs.length || !outputs.length) return setPlan(null);
    const timer = setTimeout(
      () => stockApi.previewTransform(payload).then((p) => (setPlan(p), setPlanError("")), (x) => (setPlan(null), setPlanError(err(x)))),
      250,
    );
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  async function validate() {
    if (!window.confirm(t("tr_confirm"))) return;
    try {
      const id = await stockApi.validateTransform({ ...payload, note: note.trim() || null });
      onDone(id, t("tr_done", { id }));
    } catch (x) {
      setError(err(x));
    }
  }

  async function saveTemplate(asNew: boolean) {
    const name = asNew ? window.prompt(t("tr_template_name"), current?.name ?? "") : current?.name;
    if (!name?.trim()) return;
    const w = inputs.reduce((s, l) => s + weightOf(l), 0);
    try {
      const lines = [
        ...inputs.map((l) => ({ kind: "in" as const, product_id: l.product_id, qty: num(l.qty) ?? 0, weight: weightOf(l) || null, yield_pct: null, coef: null })),
        ...outputs.map((l) => ({
          kind: "out" as const, product_id: l.product_id, qty: num(l.qty) ?? 0, weight: null,
          yield_pct: w ? Math.round((weightOf(l) / w) * 1000) / 10 : l.yield_pct, coef: num(l.coef),
        })),
      ];
      const id = await stockApi.saveTransformTemplate({ id: asNew ? null : current?.id ?? null, name: name.trim(), note: current?.note ?? null, lines });
      const list = await stockApi.transformTemplates();
      setTemplates(list);
      setCurrent(list.find((x) => x.id === id) ?? null);
      setError("");
      onTemplate(t("tr_template_saved"));
    } catch (x) {
      setError(err(x));
    }
  }

  const set = (list: Draft[], fn: (l: Draft[]) => void, key: number, patch: Partial<Draft>) => fn(list.map((l) => (l.key === key ? { ...l, ...patch } : l)));
  const planOut = (i: number) => plan?.outputs[i];

  const table = (kind: "in" | "out") => {
    const list = kind === "in" ? inputs : outputs;
    const setList = kind === "in" ? setInputs : setOutputs;
    return (
      <div className="tr-section">
        <h3>{t(kind === "in" ? "tr_inputs" : "tr_outputs")}</h3>
        <ProductSearch
          placeholder={t(kind === "in" ? "tr_add_input" : "tr_add_output")}
          onPick={(p) => setList([...list, fromPicked(p)])}
        />
        {list.length > 0 && (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("product")}</th>
                  <th className="num">{t("qty")}</th>
                  <th className="num">{t("tr_weight")}</th>
                  {kind === "out" && <th className="num">{t("tr_coef")}</th>}
                  {kind === "out" && <th>{t("tr_expiry")}</th>}
                  <th className="num">{kind === "in" ? t("tr_input_cost") : t("tr_total_cost")}</th>
                  {kind === "out" && <th className="num">{t("tr_unit_cost")}</th>}
                  {kind === "out" && <th className="num">{t("tr_share")}</th>}
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {list.map((l, i) => {
                  const p = kind === "in" ? plan?.inputs[i] : planOut(i);
                  return (
                    <tr key={l.key}>
                      <td>
                        {label(lang, l)}
                        {l.yield_pct != null && <div className="muted small">{t("tr_yield_pct")} {pctText(l.yield_pct)}</div>}
                      </td>
                      <td className="num">
                        <input className="num" inputMode="decimal" value={l.qty} aria-label={t("qty")}
                          onChange={(e) => set(list, setList, l.key, { qty: e.target.value })} />
                        <span className="muted"> {l.uom === "kg" ? "kg" : ""}</span>
                      </td>
                      <td className="num">
                        {l.uom === "kg" ? (
                          <span className="muted">{l.qty ? kgText(num(l.qty) ?? 0) : ""}</span>
                        ) : (
                          <input className="num" inputMode="decimal" value={l.weight} aria-label={t("tr_weight")}
                            onChange={(e) => set(list, setList, l.key, { weight: e.target.value })} />
                        )}
                      </td>
                      {kind === "out" && (
                        <td className="num">
                          <input className="num" inputMode="decimal" value={l.coef} aria-label={t("tr_coef")}
                            placeholder={p ? fmt(p.coef, 2) : ""} onChange={(e) => set(list, setList, l.key, { coef: e.target.value })} />
                        </td>
                      )}
                      {kind === "out" && (
                        <td>
                          {l.track_lots && (
                            <input type="date" value={l.expiry} aria-label={t("tr_expiry")}
                              onChange={(e) => set(list, setList, l.key, { expiry: e.target.value })} />
                          )}
                        </td>
                      )}
                      <td className="num">{p ? money(p.total_cost) : ""}</td>
                      {kind === "out" && (
                        <td className="num">
                          {p ? money(p.unit_cost) : ""}
                          {p && l.uom !== "kg" && p.weight > 0 && <div className="muted small">{money(Math.round(p.total_cost / p.weight))} / kg</div>}
                        </td>
                      )}
                      {kind === "out" && <td className="num">{p ? pctText(p.share) : ""}</td>}
                      <td className="actions">
                        <button type="button" className="ghost" onClick={() => setList(list.filter((x) => x.key !== l.key))}>{t("tr_remove")}</button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    );
  };

  return (
    <>
      <div className="toolbar">
        <label className="inline-field">
          {t("tr_template")}
          <select
            value={current?.id ?? ""}
            onChange={(e) => load(templates.find((x) => x.id === Number(e.target.value)) ?? null)}
          >
            <option value="">{t("tr_no_template")}</option>
            {templates.map((x) => (
              <option key={x.id} value={x.id}>{x.name}</option>
            ))}
          </select>
        </label>
        {current && (
          <label className="inline-field">
            {t("tr_fill_weight")}
            <input inputMode="decimal" value={total} onChange={(e) => setTotal(e.target.value)} onKeyDown={(e) => e.key === "Enter" && applyTotal()} />
            <button type="button" onClick={applyTotal}>{t("tr_apply")}</button>
          </label>
        )}
      </div>
      {table("in")}
      {table("out")}
      <p className="hint">{t("tr_coef_hint")} {t("tr_waste_hint")}</p>
      {planError && <p className="msg error">{planError}</p>}
      {plan && (
        <div className="tr-kpis">
          <div className="stat"><span className="muted">{t("tr_input_weight")}</span><strong>{kgText(plan.input_weight)}</strong></div>
          <div className="stat"><span className="muted">{t("tr_output_weight")}</span><strong>{kgText(plan.output_weight)}</strong></div>
          <div className="stat"><span className="muted">{t("tr_yield")}</span><strong>{pctText(plan.yield_pct)}</strong></div>
          <div className="stat">
            <span className="muted">{t("tr_waste")}</span>
            <strong>{kgText(plan.waste_weight)}</strong>
            <span className="muted small">{money(plan.waste_value)}</span>
          </div>
          <div className="stat"><span className="muted">{t("tr_input_cost")}</span><strong>{money(plan.input_cost)}</strong></div>
        </div>
      )}
      {error && <p className="msg error">{error}</p>}
      <label>
        {t("tr_note")}
        <input value={note} onChange={(e) => setNote(e.target.value)} />
      </label>
      <div className="form-actions">
        <button className="primary" disabled={!plan} onClick={validate}>{t("tr_validate")}</button>
        {current && <button className="ghost" disabled={!plan} onClick={() => saveTemplate(false)}>{t("tr_save_template")}</button>}
        <button className="ghost" disabled={!plan} onClick={() => saveTemplate(true)}>{t("tr_save_as_template")}</button>
      </div>
    </>
  );
}

function History({ onOpen }: { onOpen: (id: number) => void }) {
  const { t, err } = useT();
  const [list, setList] = useState<TransformHead[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    stockApi.transforms().then(setList, (x) => setError(err(x)));
  }, []);
  if (error) return <p className="msg error">{error}</p>;
  if (!list.length) return <p className="empty">{t("tr_no_history")}</p>;
  return (
    <div className="table-wrap">
      <table className="table">
        <thead>
          <tr>
            <th>N°</th>
            <th>{t("stk_date")}</th>
            <th>{t("tr_inputs")}</th>
            <th>{t("tr_template")}</th>
            <th className="num">{t("tr_input_weight")}</th>
            <th className="num">{t("tr_yield")}</th>
            <th className="num">{t("tr_waste")}</th>
            <th className="num">{t("tr_input_cost")}</th>
            <th>{t("stk_user")}</th>
          </tr>
        </thead>
        <tbody>
          {list.map((d) => (
            <tr key={d.id} className="clickable" onClick={() => onOpen(d.id)}>
              <td>{d.id}</td>
              <td className="muted">{d.date}</td>
              <td>{d.inputs}</td>
              <td>{d.template}</td>
              <td className="num">{kgText(d.input_weight)}</td>
              <td className="num">{pctText((d.output_weight / d.input_weight) * 100)}</td>
              <td className="num">{kgText(d.waste_weight)}</td>
              <td className="num">{money(d.input_cost)}</td>
              <td className="muted">{d.user_name}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Doc({ id, onBack }: { id: number; onBack: () => void }) {
  const { t, err, lang } = useT();
  const labels = useLabels();
  const [d, setD] = useState<TransformDoc | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    stockApi.transform(id).then(setD, (x) => setError(err(x)));
  }, [id]);
  if (error) return <p className="msg error">{error}</p>;
  if (!d) return null;
  return (
    <>
      <div className="head">
        <button className="ghost" onClick={onBack}>{t("tr_back")}</button>
        <h2>{t("tr_doc", { id: d.id })}</h2>
        <span className="muted">{d.date} · {d.user_name}{d.template ? ` · ${d.template}` : ""}</span>
      </div>
      {d.note && <p className="hint">{d.note}</p>}
      <div className="tr-kpis">
        <div className="stat"><span className="muted">{t("tr_input_weight")}</span><strong>{kgText(d.input_weight)}</strong></div>
        <div className="stat"><span className="muted">{t("tr_output_weight")}</span><strong>{kgText(d.output_weight)}</strong></div>
        <div className="stat"><span className="muted">{t("tr_yield")}</span><strong>{pctText((d.output_weight / d.input_weight) * 100)}</strong></div>
        <div className="stat"><span className="muted">{t("tr_waste")}</span><strong>{kgText(d.waste_weight)}</strong><span className="muted small">{money(d.waste_value)}</span></div>
        <div className="stat"><span className="muted">{t("tr_input_cost")}</span><strong>{money(d.input_cost)}</strong></div>
      </div>
      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th></th>
              <th>{t("product")}</th>
              <th className="num">{t("qty")}</th>
              <th className="num">{t("tr_weight")}</th>
              <th className="num">{t("tr_coef")}</th>
              <th className="num">{t("tr_total_cost")}</th>
              <th className="num">{t("tr_unit_cost")}</th>
              <th>{t("stk_lot")}</th>
            </tr>
          </thead>
          <tbody>
            {d.lines.map((l, i) => (
              <tr key={i}>
                <td className={l.kind === "in" ? "neg" : "pos"}>{l.kind === "in" ? "−" : "+"}</td>
                <td>
                  {label(lang, l)}
                  {l.kind === "in" && l.waste_qty > 0 && (
                    <div className="muted small">{labels.reason("waste")} : {qty(Math.round(l.waste_qty * 1000) / 1000)}</div>
                  )}
                </td>
                <td className="num">{qty(l.qty)}</td>
                <td className="num">{kgText(l.weight)}</td>
                <td className="num">{l.coef != null ? fmt(l.coef, 2) : ""}</td>
                <td className="num">{money(l.total_cost)}</td>
                <td className="num">{money(l.unit_cost)}</td>
                <td>{l.lot_code}{l.expiry ? ` · ${l.expiry}` : ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}

function Templates({ canEdit, onUse, onMsg }: { canEdit: boolean; onUse: (t: TransformTemplate) => void; onMsg: (m: string) => void }) {
  const { t, err, lang } = useT();
  const [list, setList] = useState<TransformTemplate[]>([]);
  const [error, setError] = useState("");
  const reload = () => stockApi.transformTemplates().then(setList, (x) => setError(err(x)));
  useEffect(() => {
    reload();
  }, []);
  async function remove(id: number) {
    if (!window.confirm(t("tr_confirm_delete"))) return;
    try {
      await stockApi.deleteTransformTemplate(id);
      onMsg(t("tr_template_deleted"));
      reload();
    } catch (x) {
      setError(err(x));
    }
  }
  return (
    <>
      <p className="hint">{t("tr_template_hint")}</p>
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("tr_template")}</th>
                <th>{t("tr_inputs")}</th>
                <th>{t("tr_outputs")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {list.map((tpl) => (
                <tr key={tpl.id}>
                  <td><strong>{tpl.name}</strong></td>
                  <td>
                    {tpl.lines.filter((l) => l.kind === "in").map((l) => (
                      <div key={l.product_id}>{label(lang, { name: l.name ?? "", name_ar: l.name_ar })} {l.weight ? `· ${kgText(l.weight)}` : ""}</div>
                    ))}
                  </td>
                  <td>
                    {tpl.lines.filter((l) => l.kind === "out").map((l) => (
                      <div key={l.product_id}>
                        {label(lang, { name: l.name ?? "", name_ar: l.name_ar })} {l.yield_pct != null ? `· ${pctText(l.yield_pct)}` : ""}
                      </div>
                    ))}
                  </td>
                  <td className="actions nowrap">
                    {canEdit && <button className="primary" onClick={() => onUse(tpl)}>{t("tr_use")}</button>}
                    {canEdit && <button className="ghost" onClick={() => remove(tpl.id)}>{t("tr_remove")}</button>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
