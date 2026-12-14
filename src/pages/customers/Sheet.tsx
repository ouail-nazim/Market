import { useEffect, useState } from "react";
import { catalogApi, PriceListRow } from "../../api/catalog";
import {
  CustomerDetail, CustomerInput, CustomerKind, customersApi, CustomerSale, LoyaltyEntry, LoyaltySettings, Statement,
} from "../../api/customers";
import { useAuth } from "../../auth";
import { Key, money, toCentimes, useT } from "../../i18n";
import { Balance, creditText, dateText, entryKey, KindBadge, kindKey, Kpi, loyaltyKey, methodKey, monthStartIso, todayIso } from "./common";
import { AdjustDialog, InvoiceForDialog, PaymentDialog, PointsDialog, printInvoice } from "./Dialogs";
import { company, invoiceNumber, printPaper, StatementPaper } from "./print";

type Tab = "statement" | "sales" | "loyalty" | "info";
const TABS: { id: Tab; label: Key }[] = [
  { id: "statement", label: "cli_tab_statement" },
  { id: "sales", label: "cli_tab_sales" },
  { id: "loyalty", label: "cli_tab_loyalty" },
  { id: "info", label: "cli_tab_info" },
];

const EMPTY: CustomerInput = {
  id: null, name: "", phone: null, address: null, loyalty_card: null, kind: "person", nif: null, rc: null, nis: null, ai: null,
  credit_allowed: false, credit_limit: 0, price_list_id: null, notes: null, active: true,
};

export default function Sheet({ id, onBack, onCreated }: { id: number | null; onBack: () => void; onCreated: (id: number) => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [c, setC] = useState<CustomerDetail | null>(null);
  const [tab, setTab] = useState<Tab>(id === null ? "info" : "statement");
  const [dialog, setDialog] = useState<"pay" | "adjust" | "points" | null>(null);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const [version, setVersion] = useState(0);
  const [loyalty, setLoyalty] = useState<LoyaltySettings | null>(null);

  useEffect(() => {
    if (id !== null) customersApi.get(id).then(setC, (x) => setError(err(x)));
  }, [id, version]);
  useEffect(() => {
    customersApi.loyaltySettings().then(setLoyalty, () => {});
  }, []);
  const changed = (text: string) => {
    setDialog(null);
    setMsg(text);
    setVersion((v) => v + 1);
  };

  if (id !== null && !c) return error ? <p className="msg error">{error}</p> : null;

  return (
    <div className="cli-view">
      <div className="toolbar cli-head">
        <button className="ghost" onClick={onBack}>
          {t("back")}
        </button>
        <h2>{c ? c.name : t("cli_new")}</h2>
        {c && <KindBadge kind={c.kind} />}
        {c && !c.active && <span className="badge off">{t("cli_inactive")}</span>}
        {c?.over_limit && <span className="badge danger">{t("cli_over_limit")}</span>}
        <span className="spacer" />
        {c && allowed("customer.payment") && (
          <button className="primary" onClick={() => setDialog("pay")}>
            {t("cli_payment_do")}
          </button>
        )}
        {c && allowed("customer.edit") && <button onClick={() => setDialog("adjust")}>{t("cli_adjust_title")}</button>}
      </div>
      {c && (
        <div className="cli-kpis">
          <Kpi label={c.balance < 0 ? t("cli_advance") : t("cli_owes")} tone={c.over_limit ? "danger" : c.balance > 0 ? "warn" : "ok"}>
            {money(Math.abs(c.balance))}
          </Kpi>
          <Kpi label={t("cli_limit")}>{creditText(t, c)}</Kpi>
          <Kpi label={t("points")}>
            {c.points}
            {loyalty && c.points > 0 && <small className="muted"> ≈ {money(c.points * loyalty.points_value)}</small>}
          </Kpi>
          <Kpi label={t("cli_bought")}>
            {money(c.sales_total)}
            <small className="muted"> · {t("cli_tickets_n", { n: c.sales_count })}</small>
          </Kpi>
          {c.aged && c.balance > 0 && (
            <div className="card cli-kpi cli-aged">
              <span className="muted">{t("cli_age_split")}</span>
              <div>
                <span>{t("cli_d0_30")} <strong>{money(c.aged.d0_30)}</strong></span>
                <span>{t("cli_d31_60")} <strong>{money(c.aged.d31_60)}</strong></span>
                <span className={c.aged.d60 ? "cli-debt" : ""}>{t("cli_d60")} <strong>{money(c.aged.d60)}</strong></span>
              </div>
            </div>
          )}
        </div>
      )}
      {c && (
        <div className="segmented cli-wrap" role="tablist">
          {TABS.map((x) => (
            <button key={x.id} role="tab" aria-selected={tab === x.id} className={tab === x.id ? "active" : ""} onClick={() => (setTab(x.id), setMsg(""))}>
              {t(x.label)}
            </button>
          ))}
        </div>
      )}
      {msg && <p className="msg ok">{msg}</p>}
      {tab === "info" && (
        <Info
          key={`${c?.id ?? "new"}-${version}`}
          c={c}
          onSaved={(newId) => {
            if (id === null) onCreated(newId);
            else changed(t("cli_saved"));
          }}
        />
      )}
      {c && tab === "statement" && <StatementTab key={version} c={c} />}
      {c && tab === "sales" && <Sales key={version} c={c} onInvoiced={(n) => changed(t("cli_invoice_done", { n: invoiceNumber({ number: n, date: todayIso() }) }))} />}
      {c && tab === "loyalty" && (
        <Loyalty key={version} c={c} settings={loyalty} onAdjust={allowed("customer.edit") ? () => setDialog("points") : undefined} />
      )}
      {c && dialog === "pay" && <PaymentDialog c={c} onClose={() => setDialog(null)} onDone={() => changed(t("cli_payment_saved", { name: c.name }))} />}
      {c && dialog === "adjust" && <AdjustDialog c={c} onClose={() => setDialog(null)} onDone={() => changed(t("cli_saved"))} />}
      {c && dialog === "points" && <PointsDialog c={c} points={c.points} onClose={() => setDialog(null)} onDone={() => changed(t("cli_saved"))} />}
    </div>
  );
}

function StatementTab({ c }: { c: CustomerDetail }) {
  const { t, err, lang } = useT();
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [s, setS] = useState<Statement | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    customersApi.statement(c.id, from || null, to || null).then(setS, (x) => setError(err(x)));
  }, [c.id, from, to]);

  return (
    <>
      <div className="toolbar">
        <label className="cli-inline">
          {t("cli_from")}
          <input type="date" value={from} max={to || undefined} onChange={(e) => setFrom(e.target.value)} />
        </label>
        <label className="cli-inline">
          {t("cli_to")}
          <input type="date" value={to} min={from || undefined} onChange={(e) => setTo(e.target.value)} />
        </label>
        <button className="ghost" onClick={() => (setFrom(monthStartIso()), setTo(todayIso()))}>
          {t("cli_this_month")}
        </button>
        <button className="ghost" onClick={() => (setFrom(""), setTo(""))}>
          {t("cli_period_all")}
        </button>
        <span className="spacer" />
        <button disabled={!s} onClick={async () => s && printPaper(lang, <StatementPaper s={s} c={await company()} />)}>
          {t("cli_print_statement")}
        </button>
      </div>
      {error && <p className="msg error">{error}</p>}
      {s && (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("cli_date")}</th>
                <th>{t("cli_operation")}</th>
                <th>{t("cli_by")}</th>
                <th className="num">{t("cli_debit")}</th>
                <th className="num">{t("cli_credit_col")}</th>
                <th className="num">{t("cli_running")}</th>
              </tr>
            </thead>
            <tbody>
              <tr className="cli-opening">
                <td />
                <td>{t("cli_opening_row")}</td>
                <td />
                <td />
                <td />
                <td className="num">
                  <Balance value={s.opening} />
                </td>
              </tr>
              {s.entries.map((e) => (
                <tr key={e.id}>
                  <td className="nowrap">{dateText(lang, e.date, true)}</td>
                  <td>
                    <span className={`badge cli-entry-${e.kind}`}>{t(entryKey(e.kind))}</span>
                    {e.sale_id && <span className="muted"> {t("cli_ticket_n", { id: e.sale_id })}</span>}
                    {e.method && <span className="muted"> · {t(methodKey(e.method))}</span>}
                    {e.note && <span className="muted"> · {e.note}</span>}
                  </td>
                  <td className="muted">{e.user}</td>
                  <td className="num">{e.amount > 0 ? money(e.amount) : ""}</td>
                  <td className="num">{e.amount < 0 ? money(-e.amount) : ""}</td>
                  <td className="num">
                    <Balance value={e.balance} />
                  </td>
                </tr>
              ))}
              {s.entries.length === 0 && (
                <tr>
                  <td colSpan={6} className="muted cli-center">
                    {t("cli_no_entry")}
                  </td>
                </tr>
              )}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={3}>{t("cli_period_total")}</td>
                <td className="num">{money(s.debit)}</td>
                <td className="num">{money(s.credit)}</td>
                <td className="num">
                  <Balance value={s.closing} strong />
                </td>
              </tr>
            </tfoot>
          </table>
        </div>
      )}
    </>
  );
}

function Sales({ c, onInvoiced }: { c: CustomerDetail; onInvoiced: (n: number) => void }) {
  const { t, err, lang } = useT();
  const [rows, setRows] = useState<CustomerSale[] | null>(null);
  const [error, setError] = useState("");
  const [pick, setPick] = useState<number | null>(null);
  useEffect(() => {
    customersApi.sales(c.id).then(setRows, (x) => setError(err(x)));
  }, [c.id]);

  async function invoice(s: CustomerSale) {
    setError("");
    if (!c.nif) return setPick(s.id);
    try {
      const inv = await printInvoice(lang, s.id);
      if (!s.invoice) onInvoiced(inv.number);
    } catch (x) {
      setError(err(x));
    }
  }

  if (rows?.length === 0) return <p className="empty">{t("cli_no_sale")}</p>;
  return (
    <>
      {error && <p className="msg error">{error}</p>}
      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>{t("cli_ticket")}</th>
              <th>{t("cli_date")}</th>
              <th>{t("store")}</th>
              <th className="num">{t("total")}</th>
              <th className="num">{t("cli_on_credit")}</th>
              <th>{t("cli_invoice")}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {rows?.map((s) => (
              <tr key={s.id}>
                <td className="nowrap">
                  #{s.id}
                  {s.kind === "refund" && <span className="badge warn">{t("cli_refund")}</span>}
                </td>
                <td className="nowrap">{dateText(lang, s.date, true)}</td>
                <td className="muted">{s.store}</td>
                <td className="num">{money(s.total)}</td>
                <td className="num">{s.credit ? money(s.credit) : ""}</td>
                <td>{s.invoice ? <span className="badge ok">{t("cli_invoice_n", { n: invoiceNumber({ number: s.invoice, date: s.invoice_date ?? s.date }) })}</span> : ""}</td>
                <td className="actions">
                  {s.kind === "sale" && (s.invoice || c.kind !== "person") && (
                    <button className="ghost" onClick={() => invoice(s)}>
                      {t(s.invoice ? "cli_invoice_reprint" : "cli_invoice_make")}
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {pick !== null && <InvoiceForDialog saleId={pick} onClose={() => setPick(null)} onDone={(n) => (setPick(null), onInvoiced(n))} />}
    </>
  );
}

function Loyalty({ c, settings, onAdjust }: { c: CustomerDetail; settings: LoyaltySettings | null; onAdjust?: () => void }) {
  const { t, err, lang } = useT();
  const [rows, setRows] = useState<LoyaltyEntry[] | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    customersApi.loyaltyHistory(c.id).then(setRows, (x) => setError(err(x)));
  }, [c.id]);
  return (
    <>
      <div className="toolbar">
        {settings && (
          <span className="muted">
            {settings.enabled
              ? t("cli_loyalty_rule", { da: money(settings.cents_per_point), value: money(settings.points_value) })
              : t("cli_loyalty_off")}
          </span>
        )}
        <span className="spacer" />
        {onAdjust && <button onClick={onAdjust}>{t("cli_points_adjust_title")}</button>}
      </div>
      {error && <p className="msg error">{error}</p>}
      {rows?.length === 0 ? (
        <p className="empty">{t("cli_no_points")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("cli_date")}</th>
                <th>{t("cli_operation")}</th>
                <th>{t("cli_by")}</th>
                <th className="num">{t("points")}</th>
              </tr>
            </thead>
            <tbody>
              {rows?.map((e) => (
                <tr key={e.id}>
                  <td className="nowrap">{dateText(lang, e.date, true)}</td>
                  <td>
                    {t(loyaltyKey(e.kind))}
                    {e.sale_id && <span className="muted"> · {t("cli_ticket_n", { id: e.sale_id })}</span>}
                    {e.note && <span className="muted"> · {e.note}</span>}
                  </td>
                  <td className="muted">{e.user}</td>
                  <td className={`num ${e.points > 0 ? "cli-advance" : "cli-debt"}`}>{e.points > 0 ? `+${e.points}` : e.points}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

const KINDS: CustomerKind[] = ["person", "reseller", "company"];

function Info({ c, onSaved }: { c: CustomerDetail | null; onSaved: (id: number) => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [f, setF] = useState<CustomerInput>(c ?? EMPTY);
  const [limit, setLimit] = useState(c?.credit_limit ? String(c.credit_limit / 100).replace(".", ",") : "");
  const [lists, setLists] = useState<PriceListRow[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const edit = c ? allowed("customer.edit") : allowed("customer.create");
  const terms = allowed("customer.edit");
  const set = (patch: Partial<CustomerInput>) => setF({ ...f, ...patch });
  useEffect(() => {
    if (f.kind === "reseller") catalogApi.listPriceLists().then((l) => setLists(l.filter((x) => x.kind === "wholesale")), () => {});
  }, [f.kind]);

  const text = (k: keyof CustomerInput, label: Key, extra: { type?: string; inputMode?: "tel" | "text" | "numeric"; required?: boolean; dir?: "ltr" } = {}) => (
    <label>
      {t(label)}
      <input
        disabled={!edit}
        type={extra.type}
        inputMode={extra.inputMode}
        required={extra.required}
        dir={extra.dir}
        value={(f[k] as string | null) ?? ""}
        onChange={(e) => set({ [k]: e.target.value || null } as Partial<CustomerInput>)}
      />
    </label>
  );

  async function save() {
    // "abc" would silently become no limit.
    if (!Number.isFinite(Number((limit || "0").replace(/\s/g, "").replace(",", ".")))) {
      setError(err("bad_limit"));
      return;
    }
    setBusy(true);
    try {
      const id = await customersApi.save({ ...f, credit_limit: toCentimes(limit || "0") });
      setError("");
      onSaved(id);
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  const business = f.kind !== "person";
  return (
    <>
      {error && <p className="msg error">{error}</p>}
      <form className="card form cli-form" onSubmit={(e) => (e.preventDefault(), save())}>
        <h3>{t("cli_identity")}</h3>
        <div className="cli-wide">
          <div className="segmented cli-wrap" role="tablist" aria-label={t("cli_kind")}>
            {KINDS.map((k) => (
              <button type="button" key={k} disabled={!edit} className={f.kind === k ? "active" : ""} onClick={() => set({ kind: k })}>
                {t(kindKey(k))}
              </button>
            ))}
          </div>
          <p className="hint">{t(`cli_kind_${f.kind}_hint` as Key)}</p>
        </div>
        <label>
          {t(f.kind === "company" ? "cli_company_name" : "name")}
          <input required disabled={!edit} autoFocus={!c} value={f.name} onChange={(e) => set({ name: e.target.value })} />
        </label>
        {text("phone", "phone", { type: "tel", inputMode: "tel" })}
        {text("address", "cli_address")}
        {text("loyalty_card", "loyalty_card", { dir: "ltr" })}
        {business && (
          <>
            <h3>{t("cli_legal")}</h3>
            {text("nif", "cli_nif", { required: f.kind === "company", dir: "ltr", inputMode: "numeric" })}
            {text("rc", "cli_rc", { dir: "ltr" })}
            {text("nis", "cli_nis", { dir: "ltr", inputMode: "numeric" })}
            {text("ai", "cli_ai", { dir: "ltr", inputMode: "numeric" })}
          </>
        )}
        {f.kind === "reseller" && (
          <label>
            {t("cli_price_list")}
            <select
              disabled={!edit || !terms}
              value={f.price_list_id ?? ""}
              onChange={(e) => set({ price_list_id: e.target.value ? Number(e.target.value) : null })}
            >
              <option value="">{t("cli_price_list_none")}</option>
              {c?.price_list_id && !lists.some((l) => l.id === c.price_list_id) && <option value={c.price_list_id}>{c.price_list}</option>}
              {lists.map((l) => (
                <option key={l.id} value={l.id}>
                  {l.name}
                </option>
              ))}
            </select>
          </label>
        )}
        <h3>{t("cli_credit_terms")}</h3>
        <label className="cli-check">
          <input type="checkbox" disabled={!edit || !terms} checked={f.credit_allowed} onChange={(e) => set({ credit_allowed: e.target.checked })} />
          {t("cli_credit_allowed")}
        </label>
        <label>
          {t("cli_limit_da")}
          <input disabled={!edit || !terms || !f.credit_allowed} inputMode="decimal" value={limit} onChange={(e) => setLimit(e.target.value)} placeholder="0" />
        </label>
        <p className="hint cli-wide">{t(terms ? "cli_credit_hint" : "cli_credit_manager_only")}</p>
        <label className="cli-wide">
          {t("cli_notes")}
          <textarea disabled={!edit} value={f.notes ?? ""} onChange={(e) => set({ notes: e.target.value || null })} />
        </label>
        {c && (
          <label className="cli-check">
            <input type="checkbox" disabled={!edit} checked={f.active} onChange={(e) => set({ active: e.target.checked })} />
            {t("cli_active")}
          </label>
        )}
        {edit && (
          <div className="form-actions">
            <button type="submit" className="primary" disabled={busy || !f.name.trim()}>
              {t("save")}
            </button>
          </div>
        )}
      </form>
    </>
  );
}
