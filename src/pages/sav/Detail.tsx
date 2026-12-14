import { FormEvent, useEffect, useState } from "react";
import { NEXT_STATES, SavDetail, SavEvent, SavMethod, savApi, SavState } from "../../api/sav";
import { useAuth } from "../../auth";
import { Key, money, useT } from "../../i18n";
import { accKey, centimes, dateText, Modal, PayFields, StateBadge, stateKey } from "./common";
import { Paper, printSav } from "./print";

type Dialog = { kind: "state"; to: SavState } | { kind: "deposit" } | { kind: "deliver" } | { kind: "part" } | null;

const ACC = ["charger", "cable", "case", "sim", "memory", "box", "earphones"];

export default function Detail({ id, onBack, onEdit }: { id: number; onBack: () => void; onEdit: () => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [d, setD] = useState<SavDetail | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [dialog, setDialog] = useState<Dialog>(null);
  const [code, setCode] = useState<string | null>(null);
  const [paper, setPaper] = useState<Paper>(() => (localStorage.getItem("sav_paper") as Paper) || "80");
  const edit = allowed("sav.edit");

  const load = () => savApi.get(id).then(setD, (x) => setError(err(x)));
  useEffect(() => {
    load();
  }, [id]);
  if (!d) return error ? <p className="msg error">{error}</p> : null;

  const open = d.state !== "delivered" && d.state !== "cancelled";
  const parts = d.parts.reduce((s, p) => s + p.total, 0);
  const due = d.charge - d.paid;
  const done = (msg = "") => {
    setDialog(null);
    setOk(msg);
    setError("");
    load();
  };
  const run = async (f: () => Promise<unknown>) => {
    try {
      await f();
      done();
    } catch (x) {
      setError(err(x));
    }
  };
  const print = (kind: "receipt" | "delivery") => printSav(lang, paper, kind, d).catch((x) => setError(err(x)));
  const pickPaper = (p: Paper) => (localStorage.setItem("sav_paper", p), setPaper(p));

  async function showCode() {
    if (code !== null) return setCode(null);
    try {
      setCode((await savApi.unlockCode(id)) ?? "");
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <div className="sav-view">
      <div className="toolbar sav-head">
        <button className="ghost" onClick={onBack}>
          ← {t("sav_back_list")}
        </button>
        <h2><bdi dir="ltr">{d.number}</bdi></h2>
        <StateBadge state={d.state} />
        {d.late === 1 && <span className="badge danger">{t("sav_late")}</span>}
        {d.warranty === 1 && <span className="badge ok">{t("sav_warranty_badge")}</span>}
        <span className="spacer" />
        {edit && open && (
          <button className="ghost" onClick={onEdit}>
            {t("sav_edit")}
          </button>
        )}
        {edit && open && (
          <button className="ghost" onClick={() => setDialog({ kind: "deposit" })}>
            {t("sav_add_deposit")}
          </button>
        )}
        {edit && (d.state === "ready" || d.state === "unrepairable") && (
          <button className="primary" onClick={() => setDialog({ kind: "deliver" })}>
            {t("sav_deliver")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      {edit && NEXT_STATES[d.state].length > 0 && (
        <div className="sav-steps">
          {NEXT_STATES[d.state].map((s) => (
            <button key={s} className={s === "cancelled" || s === "unrepairable" ? "ghost sav-danger" : s === "ready" ? "primary" : ""} onClick={() => setDialog({ kind: "state", to: s })}>
              {t(`sav_to_${s}` as Key)}
            </button>
          ))}
        </div>
      )}

      <div className="sav-print">
        <span className="muted">{t("sav_paper")}</span>
        <div className="segmented">
          {(["80", "a5"] as const).map((p) => (
            <button key={p} className={paper === p ? "active" : ""} onClick={() => pickPaper(p)}>
              {t(p === "80" ? "sav_paper_80" : "sav_paper_a5")}
            </button>
          ))}
        </div>
        <button className="ghost" onClick={() => print("receipt")}>🖶 {t("sav_print_receipt")}</button>
        {(d.state === "ready" || d.state === "delivered" || d.state === "unrepairable") && (
          <button className="ghost" onClick={() => print("delivery")}>🖶 {t("sav_print_delivery")}</button>
        )}
      </div>

      <div className="sav-grid">
        <section className="card sav-card">
          <h3>{t("sav_form_customer")} · {t("sav_form_device")}</h3>
          <dl className="sav-dl">
            <dt>{t("sav_customer")}</dt>
            <dd>
              {d.customer_name}
              {d.customer_phone && <> · <bdi dir="ltr">{d.customer_phone}</bdi></>}
            </dd>
            <dt>{t("sav_device")}</dt>
            <dd>{d.device || d.product}</dd>
            {d.imei && (
              <>
                <dt>{t("sav_imei")}</dt>
                <dd><bdi dir="ltr">{d.imei}</bdi></dd>
              </>
            )}
            {d.serial_id && (
              <>
                <dt>{t("sav_warranty_badge")}</dt>
                <dd>
                  {d.sold_at && t("sav_sold_on", { d: dateText(d.sold_at) })}
                  {d.warranty_until && <> · {t("sav_warranty_until", { d: dateText(d.warranty_until) })}</>}
                </dd>
              </>
            )}
            <dt>{t("sav_problem")}</dt>
            <dd className="sav-pre">{d.problem}</dd>
            <dt>{t("sav_accessories")}</dt>
            <dd>{d.accessories.length ? d.accessories.map((a) => (ACC.includes(a) ? t(accKey(a)) : a)).join(", ") : t("sav_none")}</dd>
            {d.condition && (
              <>
                <dt>{t("sav_condition")}</dt>
                <dd>{d.condition}</dd>
              </>
            )}
            {d.has_unlock_code === 1 && (
              <>
                <dt>{t("sav_unlock")}</dt>
                <dd className="sav-code">
                  <bdi dir="ltr">{code ?? "••••••"}</bdi>
                  {allowed("sav.unlock_code") && (
                    <button className="ghost" onClick={showCode}>
                      {t(code === null ? "sav_unlock_show" : "sav_unlock_hide")}
                    </button>
                  )}
                </dd>
              </>
            )}
          </dl>
        </section>

        <section className="card sav-card">
          <h3>{t("sav_form_work")}</h3>
          <dl className="sav-dl">
            <dt>{t("sav_p_date")}</dt>
            <dd>{dateText(d.created, true)} · {d.created_by}</dd>
            <dt>{t("sav_technician")}</dt>
            <dd>{d.technician ?? <span className="muted">{t("sav_no_technician")}</span>}</dd>
            <dt>{t("sav_promised")}</dt>
            <dd>{dateText(d.promised) || "—"}</dd>
            {d.closed && (
              <>
                <dt>{t(d.state === "cancelled" ? "sav_state_cancelled" : "sav_state_delivered")}</dt>
                <dd>{dateText(d.closed, true)} · {d.closed_by}</dd>
              </>
            )}
            {d.estimate > 0 && (
              <>
                <dt>{t("sav_estimate").replace(/\s*\(.*\)/, "")}</dt>
                <dd>{money(d.estimate)}</dd>
              </>
            )}
            {d.diagnosis && (
              <>
                <dt>{t("sav_diagnosis")}</dt>
                <dd className="sav-pre">{d.diagnosis}</dd>
              </>
            )}
            {d.note && (
              <>
                <dt>{t("sav_note")}</dt>
                <dd className="sav-pre">{d.note}</dd>
              </>
            )}
          </dl>
        </section>

        <section className="card sav-card">
          <div className="sav-card-head">
            <h3>{t("sav_parts")}</h3>
            {edit && open && (
              <button className="ghost" onClick={() => setDialog({ kind: "part" })}>
                + {t("sav_add_part")}
              </button>
            )}
          </div>
          {d.parts.length === 0 ? (
            <p className="muted">{t("sav_no_parts")}</p>
          ) : (
            <table className="sav-mini">
              <tbody>
                {d.parts.map((p) => (
                  <tr key={p.id}>
                    <td>
                      {p.qty} × {lang === "ar" && p.name_ar ? p.name_ar : p.name}
                    </td>
                    <td className="num">{money(p.total)}</td>
                    <td className="actions">
                      {edit && open && (
                        <button className="icon-btn" title={t("sav_part_remove")} aria-label={t("sav_part_remove")}
                          onClick={() => run(() => savApi.removePart(p.id))}>
                          ✕
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>

        <section className="card sav-card">
          <h3>{t("sav_money")}</h3>
          <table className="sav-mini">
            <tbody>
              <tr>
                <td>{t("sav_charge_labour")}</td>
                <td className="num">{money(d.labour)}</td>
              </tr>
              <tr>
                <td>{t("sav_charge_parts")}</td>
                <td className="num">{money(parts)}</td>
              </tr>
              {d.warranty === 1 && (
                <tr>
                  <td colSpan={2} className="muted">{t("sav_charge_warranty")}</td>
                </tr>
              )}
              <tr className="sav-strong">
                <td>{t("sav_charge_total")}</td>
                <td className="num">{money(d.charge)}</td>
              </tr>
              {d.payments.map((p) => (
                <tr key={p.id} className="muted">
                  <td>
                    {t(p.kind === "deposit" ? "sav_pay_deposit" : p.kind === "final" ? "sav_pay_final" : "sav_pay_refund")} ·{" "}
                    {t(`till_method_${p.method}` as Key)}
                    {p.register ? ` · ${p.register}` : ""} · {dateText(p.date)}
                  </td>
                  <td className="num">{money(p.amount)}</td>
                </tr>
              ))}
              <tr className="sav-strong">
                <td>{t("sav_due")}</td>
                <td className={`num ${due > 0 ? "sav-debt" : ""}`}>{money(due)}</td>
              </tr>
            </tbody>
          </table>
        </section>

        {d.warranty === 1 && <Supplier d={d} edit={edit && open} onDone={() => done()} />}

        <section className="card sav-card sav-timeline-card">
          <h3>{t("sav_timeline")}</h3>
          <ol className="sav-timeline">
            {[...d.events].reverse().map((e) => (
              <li key={e.id} className={e.kind === "state" || e.kind === "created" ? "major" : ""}>
                <span className="sav-dot" />
                <div>
                  <strong>{eventText(t, e)}</strong>
                  {e.kind === "state" && e.note && <div className="sav-pre">{e.note}</div>}
                  <div className="muted sav-small">
                    {dateText(e.date, true)} · {e.user_name}
                  </div>
                </div>
              </li>
            ))}
          </ol>
        </section>
      </div>

      {dialog?.kind === "state" && <StateDialog d={d} to={dialog.to} onClose={() => setDialog(null)} onDone={done} />}
      {dialog?.kind === "deposit" && <DepositDialog d={d} onClose={() => setDialog(null)} onDone={done} />}
      {dialog?.kind === "deliver" && (
        <DeliverDialog d={d} onClose={() => setDialog(null)} onDone={async () => {
          done(t("sav_deliver_confirm"));
          printSav(lang, paper, "delivery", await savApi.get(id)).catch(() => {});
        }} />
      )}
      {dialog?.kind === "part" && <PartDialog d={d} onClose={() => setDialog(null)} onDone={() => done()} />}
    </div>
  );
}

function eventText(t: ReturnType<typeof useT>["t"], e: SavEvent) {
  switch (e.kind) {
    case "created":
      return t("sav_ev_created");
    case "updated":
      return t("sav_ev_updated");
    case "state":
      return t("sav_ev_state", { s: e.state ? t(stateKey(e.state)) : "" });
    case "payment":
    case "refund":
      return t(e.kind === "payment" ? "sav_ev_payment" : "sav_ev_refund", {
        x: `${money(Math.abs(e.amount ?? 0))}${e.note ? ` · ${t(`till_method_${e.note}` as Key)}` : ""}`,
      });
    default:
      return t(`sav_ev_${e.kind}` as Key, { x: e.note ?? "" });
  }
}

function Supplier({ d, edit, onDone }: { d: SavDetail; edit: boolean; onDone: () => void }) {
  const { t, err } = useT();
  const [name, setName] = useState(d.supplier ?? "");
  const [sent, setSent] = useState(d.supplier_sent ?? "");
  const [back, setBack] = useState(d.supplier_back ?? "");
  const [error, setError] = useState("");
  async function save(e: FormEvent) {
    e.preventDefault();
    try {
      await savApi.supplier(d.id, name.trim() || null, sent || null, back || null);
      setError("");
      onDone();
    } catch (x) {
      setError(err(x));
    }
  }
  return (
    <section className="card sav-card">
      <h3>{t("sav_supplier")}</h3>
      <form className="sav-supplier" onSubmit={save}>
        <label>
          {t("sav_supplier_name")}
          <input disabled={!edit} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label>
          {t("sav_supplier_sent")}
          <input disabled={!edit} type="date" value={sent} onChange={(e) => setSent(e.target.value)} />
        </label>
        <label>
          {t("sav_supplier_back")}
          <input disabled={!edit} type="date" min={sent || undefined} value={back} onChange={(e) => setBack(e.target.value)} />
        </label>
        {error && <p className="msg error">{error}</p>}
        {edit && (
          <div>
            <button className="ghost" type="submit">{t("sav_supplier_save")}</button>
          </div>
        )}
      </form>
    </section>
  );
}

function StateDialog({ d, to, onClose, onDone }: { d: SavDetail; to: SavState; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const { me } = useAuth();
  const [note, setNote] = useState("");
  const [method, setMethod] = useState<SavMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const refund = to === "cancelled" && d.paid > 0;
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await savApi.setState(d.id, to, note.trim() || null, method, method === "cash" ? till : null);
      onDone();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }
  return (
    <Modal title={t(`sav_to_${to}` as Key)} onClose={onClose}>
      <form className="modal-form sav-dialog" onSubmit={submit}>
        <p className="sav-who">
          <bdi dir="ltr">{d.number}</bdi> · {d.device || d.product}
        </p>
        <label>
          {t("sav_state_note")}
          <input autoFocus value={note} onChange={(e) => setNote(e.target.value)} />
        </label>
        {refund && (
          <>
            <p className="msg warn">{t("sav_cancel_refund", { x: money(d.paid) })}</p>
            <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />
          </>
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy}>{t("sav_confirm")}</button>
        </div>
      </form>
    </Modal>
  );
}

function DepositDialog({ d, onClose, onDone }: { d: SavDetail; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const { me } = useAuth();
  const [amount, setAmount] = useState("");
  const [method, setMethod] = useState<SavMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const value = centimes(amount);
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!value) return;
    setBusy(true);
    try {
      await savApi.deposit(d.id, value, method, method === "cash" ? till : null);
      onDone();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }
  return (
    <Modal title={t("sav_add_deposit")} onClose={onClose}>
      <form className="modal-form sav-dialog" onSubmit={submit}>
        <p className="sav-who">
          <span><bdi dir="ltr">{d.number}</bdi> · {d.customer_name}</span>
          <span>{t("sav_due")} : {money(d.charge - d.paid)}</span>
        </p>
        <label>
          {t("sav_amount")}
          <input autoFocus className="sav-big" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
        </label>
        <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy || !value}>{t("sav_confirm")}</button>
        </div>
      </form>
    </Modal>
  );
}

function DeliverDialog({ d, onClose, onDone }: { d: SavDetail; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const { me } = useAuth();
  const [method, setMethod] = useState<SavMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const due = d.charge - d.paid;
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await savApi.deliver(d.id, method, method === "cash" ? till : null);
      onDone();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }
  return (
    <Modal title={t("sav_deliver_title")} onClose={onClose}>
      <form className="modal-form sav-dialog" onSubmit={submit}>
        <p className="sav-who">
          <span><bdi dir="ltr">{d.number}</bdi> · {d.customer_name}</span>
          <span>{d.device || d.product}</span>
        </p>
        <table className="sav-mini">
          <tbody>
            <tr>
              <td>{t("sav_charge_total")}</td>
              <td className="num">{money(d.charge)}</td>
            </tr>
            <tr>
              <td>{t("sav_paid")}</td>
              <td className="num">{money(d.paid)}</td>
            </tr>
          </tbody>
        </table>
        <p className={`sav-due ${due < 0 ? "warn" : ""}`}>
          {due > 0 ? t("sav_deliver_due", { x: money(due) }) : due < 0 ? t("sav_deliver_refund", { x: money(-due) }) : t("sav_deliver_nothing")}
        </p>
        {due !== 0 && <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />}
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy}>{t("sav_deliver_confirm")}</button>
        </div>
      </form>
    </Modal>
  );
}

function PartDialog({ d, onClose, onDone }: { d: SavDetail; onClose: () => void; onDone: () => void }) {
  const { t, err, lang } = useT();
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<Awaited<ReturnType<typeof savApi.products>>>([]);
  const [pick, setPick] = useState<(typeof items)[number] | null>(null);
  const [qty, setQty] = useState("1");
  const [price, setPrice] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    if (pick) return;
    const h = setTimeout(() => savApi.products(query).then(setItems, (x) => setError(err(x))), 200);
    return () => clearTimeout(h);
  }, [query, pick]);
  async function submit(e: FormEvent) {
    e.preventDefault();
    const q = Number(qty.replace(",", "."));
    const p = centimes(price);
    if (!pick || !(q > 0) || p === null) return setError(err("bad_qty"));
    try {
      await savApi.addPart(d.id, pick.id, q, price.trim() ? p : null);
      onDone();
    } catch (x) {
      setError(err(x));
    }
  }
  const name = (x: { name: string; name_ar: string | null }) => (lang === "ar" && x.name_ar ? x.name_ar : x.name);
  return (
    <Modal title={t("sav_add_part")} onClose={onClose} wide>
      <form className="modal-form sav-dialog" onSubmit={submit}>
        {pick ? (
          <p className="sav-who">
            <strong>{name(pick)}</strong>
            <button type="button" className="ghost" onClick={() => setPick(null)}>{t("sav_change")}</button>
          </p>
        ) : (
          <>
            <input autoFocus placeholder={t("sav_part_search")} aria-label={t("sav_part_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
            <div className="sav-pick">
              {items.map((x) => (
                <button type="button" key={x.id} disabled={x.track_serials === 1} onClick={() => (setPick(x), setPrice(String(x.sale_price / 100).replace(".", ",")))}>
                  <strong>{name(x)}</strong>
                  <span className="muted">
                    {money(x.sale_price)} · {t("sav_part_stock", { n: x.stock })}
                  </span>
                </button>
              ))}
            </div>
          </>
        )}
        {pick && (
          <div className="sav-two">
            <label>
              {t("sav_part_qty")}
              <input autoFocus inputMode="decimal" value={qty} onChange={(e) => setQty(e.target.value)} />
            </label>
            <label>
              {t("sav_part_price")}
              <input inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} />
            </label>
          </div>
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={!pick}>{t("sav_add_part")}</button>
        </div>
      </form>
    </Modal>
  );
}
