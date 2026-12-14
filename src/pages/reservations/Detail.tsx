import { FormEvent, useEffect, useState } from "react";
import { ResDetail, ResEvent, ResMethod, reservationApi, ResPlan, ResSettings } from "../../api/reservation";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { centimes, dateText, lineName, MethodSelect, methodKey, Modal, PayFields, qtyText, StateBadge, stateKey, TillPicker } from "./common";
import { Paper, printReservation } from "./print";

type Dialog = "deposit" | "pickup" | "cancel" | null;

export default function Detail({ id, onBack, onEdit }: { id: number; onBack: () => void; onEdit: () => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [d, setD] = useState<ResDetail | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [dialog, setDialog] = useState<Dialog>(null);
  const [paper, setPaper] = useState<Paper>(() => (localStorage.getItem("res_paper") as Paper) || "80");
  const edit = allowed("reservation.edit");

  const load = () => reservationApi.get(id).then(setD, (x) => setError(err(x)));
  useEffect(() => {
    load();
  }, [id]);
  if (!d) return error ? <p className="msg error">{error}</p> : null;

  const open = d.state === "pending" || d.state === "ready";
  const rest = d.total - d.paid;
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
  const pickPaper = (p: Paper) => (localStorage.setItem("res_paper", p), setPaper(p));

  return (
    <div className="res-view">
      <div className="toolbar res-head">
        <button className="ghost" onClick={onBack}>
          ← {t("res_back_list")}
        </button>
        <h2><bdi dir="ltr">{d.number}</bdi></h2>
        <StateBadge state={d.state} expired={d.expired} />
        <span className="spacer" />
        {edit && open && <button className="ghost" onClick={onEdit}>{t("res_edit")}</button>}
        {edit && open && <button className="ghost" onClick={() => setDialog("deposit")}>{t("res_add_deposit")}</button>}
        {edit && open && <button className="primary" onClick={() => setDialog("pickup")}>{t("res_pickup_action")}</button>}
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      {edit && open && (
        <div className="res-steps">
          {d.state === "pending" ? (
            <button onClick={() => run(() => reservationApi.ready(id, true))}>{t("res_to_ready")}</button>
          ) : (
            <button onClick={() => run(() => reservationApi.ready(id, false))}>{t("res_to_pending")}</button>
          )}
          <button className="ghost res-danger" onClick={() => setDialog("cancel")}>{t("res_cancel")}</button>
        </div>
      )}

      <div className="res-print">
        <span className="muted">{t("res_paper")}</span>
        <div className="segmented">
          {(["80", "a5"] as const).map((p) => (
            <button key={p} className={paper === p ? "active" : ""} onClick={() => pickPaper(p)}>
              {t(p === "80" ? "res_paper_80" : "res_paper_a5")}
            </button>
          ))}
        </div>
        <button className="ghost" onClick={() => printReservation(lang, paper, d).catch((x) => setError(err(x)))}>🖶 {t("res_print")}</button>
      </div>

      <div className="res-grid">
        <section className="card res-card">
          <h3>{t("res_form_customer")} · {t("res_form_dates")}</h3>
          <dl className="res-dl">
            <dt>{t("res_customer")}</dt>
            <dd>
              {d.customer_name}
              {d.customer_phone && <> · <bdi dir="ltr">{d.customer_phone}</bdi></>}
            </dd>
            <dt>{t("res_created")}</dt>
            <dd>{dateText(d.created, true)} · {d.created_by}</dd>
            <dt>{t("res_pickup_date")}</dt>
            <dd>{dateText(d.pickup_date) || "—"}</dd>
            <dt>{t("res_hold_until")}</dt>
            <dd className={d.expired ? "res-danger" : ""}>{dateText(d.hold_until)}</dd>
            {d.closed && (
              <>
                <dt>{t(stateKey(d.state))}</dt>
                <dd>{dateText(d.closed, true)}{d.closed_by ? ` · ${d.closed_by}` : ""}</dd>
              </>
            )}
            {d.deposit_outcome && (
              <>
                <dt>{t("res_deposit")}</dt>
                <dd>{t(d.deposit_outcome === "kept" ? "res_outcome_kept" : "res_outcome_refunded")}</dd>
              </>
            )}
            {d.note && (
              <>
                <dt>{t("res_note")}</dt>
                <dd className="res-pre">{d.note}</dd>
              </>
            )}
          </dl>
        </section>

        <section className="card res-card">
          <h3>{t("res_money")}</h3>
          <table className="res-mini">
            <tbody>
              <tr className="res-strong">
                <td>{t("res_total")}</td>
                <td className="num">{money(d.total)}</td>
              </tr>
              {d.payments.map((p) => (
                <tr key={p.id} className="muted">
                  <td>
                    {t(p.kind === "deposit" ? "res_pay_deposit" : "res_pay_refund")} · {t(methodKey(p.method))}
                    {p.register ? ` · ${p.register}` : ""} · {dateText(p.date)}
                  </td>
                  <td className="num">{money(p.amount)}</td>
                </tr>
              ))}
              {open && (
                <tr className="res-strong">
                  <td>{t("res_rest")}</td>
                  <td className={`num ${rest > 0 ? "res-debt" : ""}`}>{money(rest)}</td>
                </tr>
              )}
              {d.sale_total !== null && (
                <tr className="res-strong">
                  <td>{t("res_sale_total")}</td>
                  <td className="num">{money(d.sale_total)}</td>
                </tr>
              )}
            </tbody>
          </table>
        </section>

        <section className="card res-card res-full">
          <h3>{t("res_form_items")}</h3>
          <div className="table-wrap">
            <table className="res-mini">
              <tbody>
                {d.lines.map((l) => (
                  <tr key={l.id}>
                    <td>
                      {qtyText(l.qty)} × {lineName(lang, l)}
                      {l.product_id && l.label && <div className="muted res-small">{l.label}</div>}
                      {!l.product_id && <div className="res-small res-warn">{t("res_not_linked")}</div>}
                      {open && l.product_id && l.stock !== undefined && l.stock < l.qty && (
                        <div className="res-small res-warn">{t("res_not_in_stock", { s: qtyText(l.stock) })}</div>
                      )}
                    </td>
                    <td className="num">{money(l.unit_price)}</td>
                    <td className="num">{money(l.total)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        <section className="card res-card res-full">
          <h3>{t("res_timeline")}</h3>
          <ol className="res-timeline">
            {[...d.events].reverse().map((e) => (
              <li key={e.id} className={e.kind === "state" || e.kind === "created" || e.kind === "expired" ? "major" : ""}>
                <span className="res-dot" />
                <div>
                  <strong>{eventText(t, e)}</strong>
                  {e.kind === "state" && e.note && <div className="res-pre">{e.note}</div>}
                  <div className="muted res-small">
                    {dateText(e.date, true)}{e.user_name ? ` · ${e.user_name}` : ""}
                  </div>
                </div>
              </li>
            ))}
          </ol>
        </section>
      </div>

      {dialog === "deposit" && <DepositDialog d={d} onClose={() => setDialog(null)} onDone={() => done()} />}
      {dialog === "cancel" && <CancelDialog d={d} onClose={() => setDialog(null)} onDone={() => done(t("res_cancel_done"))} />}
      {dialog === "pickup" && (
        <PickupDialog d={d} onClose={() => setDialog(null)} onDone={(change) => done(change > 0 ? t("res_pickup_done_change", { x: money(change) }) : t("res_pickup_done"))} />
      )}
    </div>
  );
}

function eventText(t: ReturnType<typeof useT>["t"], e: ResEvent) {
  switch (e.kind) {
    case "created":
      return t("res_ev_created");
    case "updated":
      return t("res_ev_updated");
    case "expired":
      return t("res_ev_expired");
    case "state":
      return e.state === "cancelled" && e.amount
        ? t("res_ev_cancel_kept", { x: money(e.amount) })
        : t("res_ev_state", { s: e.state ? t(stateKey(e.state)) : "" });
    default:
      return t(e.kind === "deposit" ? "res_ev_deposit" : "res_ev_refund", {
        x: `${money(Math.abs(e.amount ?? 0))}${e.note ? ` · ${t(methodKey(e.note))}` : ""}`,
      });
  }
}

function DepositDialog({ d, onClose, onDone }: { d: ResDetail; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const { me } = useAuth();
  const [amount, setAmount] = useState("");
  const [method, setMethod] = useState<ResMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const value = centimes(amount);
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!value) return;
    setBusy(true);
    try {
      await reservationApi.deposit(d.id, value, method, method === "cash" ? till : null);
      onDone();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }
  return (
    <Modal title={t("res_add_deposit")} onClose={onClose}>
      <form className="modal-form res-dialog" onSubmit={submit}>
        <p className="res-who">
          <span><bdi dir="ltr">{d.number}</bdi> · {d.customer_name}</span>
          <span>{t("res_rest")} : {money(d.total - d.paid)}</span>
        </p>
        <label>
          {t("res_amount")}
          <input autoFocus className="res-big" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
        </label>
        <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy || !value}>{t("res_confirm")}</button>
        </div>
      </form>
    </Modal>
  );
}

function CancelDialog({ d, onClose, onDone }: { d: ResDetail; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const { me, can } = useAuth();
  const [settings, setSettings] = useState<ResSettings | null>(null);
  const [keep, setKeep] = useState(false);
  const [note, setNote] = useState("");
  const [method, setMethod] = useState<ResMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    // Expired: the setting proposes what the deposit becomes; the manager confirms or changes it.
    reservationApi.settings().then((s) => (setSettings(s), setKeep(d.expired === 1 && s.expired_deposit === "keep")), () => {});
  }, []);
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      await reservationApi.cancel(d.id, keep, note.trim() || null, method, method === "cash" ? till : null);
      onDone();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }
  return (
    <Modal title={t("res_cancel")} onClose={onClose}>
      <form className="modal-form res-dialog" onSubmit={submit}>
        <p className="res-who">
          <span><bdi dir="ltr">{d.number}</bdi> · {d.customer_name}</span>
          {d.expired === 1 && <span className="badge danger">{t("res_expired")}</span>}
        </p>
        <label>
          {t("res_cancel_note")}
          <input autoFocus value={note} onChange={(e) => setNote(e.target.value)} />
        </label>
        {d.paid > 0 && settings && (
          <>
            <div className="segmented res-choice" role="radiogroup" aria-label={t("res_deposit")}>
              <button type="button" role="radio" aria-checked={!keep} className={!keep ? "active" : ""} onClick={() => setKeep(false)}>
                {t("res_cancel_refund", { x: money(d.paid) })}
              </button>
              <button type="button" role="radio" aria-checked={keep} className={keep ? "active" : ""} onClick={() => setKeep(true)}>
                {t("res_cancel_keep", { x: money(d.paid) })}
              </button>
            </div>
            {keep && !can("reservation.cancel_keep_deposit") && <p className="muted res-small">{t("res_keep_needs_manager")}</p>}
            {!keep && <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />}
          </>
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary res-danger-btn" disabled={busy || (d.paid > 0 && !settings)}>{t("res_cancel_confirm")}</button>
        </div>
      </form>
    </Modal>
  );
}

function PickupDialog({ d, onClose, onDone }: { d: ResDetail; onClose: () => void; onDone: (change: number) => void }) {
  const { t, err, lang } = useT();
  const { me } = useAuth();
  const [method, setMethod] = useState<ResMethod>("cash");
  const [plan, setPlan] = useState<ResPlan | null>(null);
  const [tendered, setTendered] = useState("");
  const [serials, setSerials] = useState<string[]>(() => d.lines.map(() => ""));
  const [refundTill, setRefundTill] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    reservationApi.plan(d.id, method).then((p) => (setPlan(p), setError("")), (x) => (setPlan(null), setError(err(x))));
  }, [method]);
  const given = centimes(tendered);
  const change = plan && method === "cash" && given ? Math.max(0, given - plan.to_pay) : 0;
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!plan) return;
    if (method === "cash" && tendered.trim() && (given === null || given < plan.to_pay)) return setError(err("tendered_short"));
    setBusy(true);
    try {
      const codes = serials.map((s) => s.split(/[\s,;]+/).map((x) => x.trim()).filter(Boolean));
      const out = await reservationApi.pickup(d.id, {
        method, tendered: method === "cash" && tendered.trim() ? given : null, serials: codes,
        refund_session_id: plan.excess > 0 ? refundTill : null,
      });
      onDone(out.change);
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }
  return (
    <Modal title={t("res_pickup_title")} onClose={onClose} wide>
      <form className="modal-form res-dialog" onSubmit={submit}>
        <p className="res-who">
          <span><bdi dir="ltr">{d.number}</bdi> · {d.customer_name}</span>
        </p>
        {plan && (
          <table className="res-mini">
            <tbody>
              {plan.lines.map((l, i) => {
                const line = d.lines[i];
                return (
                  <tr key={l.line_id}>
                    <td>
                      {qtyText(l.qty)} × {line ? lineName(lang, line) : ""}
                      {l.price < l.agreed && <div className="res-small muted">{t("res_lower_price", { x: money(l.agreed) })}</div>}
                    </td>
                    <td className="num">{money(l.total)}</td>
                  </tr>
                );
              })}
              <tr className="res-strong">
                <td>{t("res_total")}</td>
                <td className="num">{money(plan.goods)}</td>
              </tr>
              <tr>
                <td>{t("res_deposit_used")}</td>
                <td className="num"><bdi dir="ltr">− {money(plan.applied)}</bdi></td>
              </tr>
              {plan.stamp_duty > 0 && (
                <tr>
                  <td>{t("res_stamp_duty")}</td>
                  <td className="num">{money(plan.stamp_duty)}</td>
                </tr>
              )}
            </tbody>
          </table>
        )}
        {plan && (
          <p className={`res-due ${plan.excess > 0 ? "warn" : ""}`}>
            {plan.excess > 0 ? t("res_pickup_excess", { x: money(plan.excess) }) : plan.to_pay > 0 ? t("res_pickup_due", { x: money(plan.to_pay) }) : t("res_pickup_nothing")}
          </p>
        )}
        {plan && plan.rest > 0 && (
          <div className="res-two">
            <MethodSelect method={method} onMethod={setMethod} />
            {method === "cash" && (
              <label>
                {t("res_tendered")}
                <input inputMode="decimal" value={tendered} onChange={(e) => setTendered(e.target.value)} placeholder={String(plan.to_pay / 100).replace(".", ",")} />
              </label>
            )}
          </div>
        )}
        {change > 0 && <p className="res-due">{t("res_change_due", { x: money(change) })}</p>}
        {plan && plan.excess > 0 && <TillPicker till={refundTill} onTill={setRefundTill} myName={me.name} />}
        {d.lines.map((l, i) =>
          l.track_serials === 1 ? (
            <label key={l.id}>
              {t("res_serials_for", { x: lineName(lang, l), n: qtyText(l.qty) })}
              <input dir="ltr" value={serials[i]} onChange={(e) => setSerials(serials.map((s, j) => (j === i ? e.target.value : s)))} />
            </label>
          ) : null,
        )}
        <p className="muted res-small">{t("res_pickup_hint")}</p>
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy || !plan}>{t("res_pickup_confirm")}</button>
        </div>
      </form>
    </Modal>
  );
}
