import { Fragment, useEffect, useState } from "react";
import { serialApi } from "../../api/serial";
import { Named, Transfer, TransferHead, TransferLine, stockApi } from "../../api/stock";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { label, ProductSearch, qty, StateBadge, toQty } from "./common";

const EMPTY: Transfer = {
  id: 0, from_store_id: 0, from_store: "", to_store_id: 0, to_store: "", state: "draft", note: null,
  created: "", sent: null, received: null, user_name: null, lines: [],
};

export default function Transfers() {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [list, setList] = useState<TransferHead[]>([]);
  const [openId, setOpenId] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [storeCount, setStoreCount] = useState<number | null>(null);

  useEffect(() => {
    stockApi.stores().then((s) => setStoreCount(s.length), () => {});
  }, []);
  useEffect(() => {
    if (openId === null) stockApi.transfers().then(setList, (x) => setError(err(x)));
  }, [openId]);

  if (openId !== null) return <TransferView id={openId} onBack={() => setOpenId(null)} />;

  return (
    <>
      <div className="toolbar">
        {allowed("stock.transfer") && storeCount !== 1 && (
          <button className="primary" onClick={() => setOpenId(0)}>{t("stk_new_transfer")}</button>
        )}
      </div>
      {storeCount === 1 && list.length === 0 && <p className="msg info">{t("stk_one_store")}</p>}
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("stk_date")}</th>
                <th>{t("stk_from")}</th>
                <th>{t("stk_to")}</th>
                <th className="num">{t("stk_lines")}</th>
                <th>{t("stk_status")}</th>
                <th>{t("stk_note")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((x) => (
                <tr key={x.id} className="clickable" onClick={() => setOpenId(x.id)}>
                  <td>{x.id}</td>
                  <td className="muted">{x.received ?? x.sent ?? x.created}</td>
                  <td>{x.from_store}</td>
                  <td>{x.to_store}</td>
                  <td className="num">{x.lines}</td>
                  <td><StateBadge state={x.state} /></td>
                  <td className="muted">{x.note}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

// id 0: a new transfer, saved on the first click.
function TransferView({ id, onBack }: { id: number; onBack: () => void }) {
  const { t, err, lang } = useT();
  const { allowed, me } = useAuth();
  const [x, setX] = useState<Transfer | null>(id ? null : { ...EMPTY, from_store_id: me.store_id ?? 0 });
  const [currentId, setCurrentId] = useState(id);
  const [stores, setStores] = useState<Named[]>([]);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const may = allowed("stock.transfer");
  const draft = x?.state === "draft" && may;

  const load = (tid: number) => stockApi.transfer(tid).then(setX, (e) => setError(err(e)));
  useEffect(() => {
    stockApi.stores().then(setStores, () => {});
    if (id) load(id);
  }, [id]);

  async function save() {
    const tid = await stockApi.saveTransfer({
      id: currentId || null,
      to_store_id: x!.to_store_id,
      note: x!.note,
      lines: x!.lines.map((l) =>
        l.track_serials ? { product_id: l.product_id, qty: l.serials?.length ?? 0, serials: l.serials ?? [] } : { product_id: l.product_id, qty: l.qty }),
    });
    setCurrentId(tid);
    return tid;
  }

  async function run(action: () => Promise<number | void>, ok?: string) {
    try {
      setMsg("");
      const tid = (await action()) || currentId;
      setError("");
      if (ok) setMsg(ok);
      await load(tid);
    } catch (e) {
      setError(err(e));
    }
  }

  if (!x) return error ? <p className="msg error">{error}</p> : null;

  return (
    <>
      <div className="toolbar">
        <button className="ghost" onClick={onBack}>{t("back")}</button>
        {currentId > 0 && (
          <div className="head">
            <h2>#{currentId}</h2>
            <StateBadge state={x.state} />
            <span className="muted">{x.from_store} → {x.to_store}</span>
          </div>
        )}
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}

      <div className="card form">
        <label>
          {t("stk_to")}
          <select
            required
            disabled={!draft}
            value={x.to_store_id || ""}
            onChange={(e) => setX({ ...x, to_store_id: Number(e.target.value) })}
          >
            <option value="">{t("stk_pick_store")}</option>
            {stores
              .filter((s) => s.id !== x.from_store_id)
              .map((s) => (
                <option key={s.id} value={s.id}>{s.name}</option>
              ))}
          </select>
        </label>
        <label>
          {t("stk_note")}
          <input disabled={!draft} value={x.note ?? ""} onChange={(e) => setX({ ...x, note: e.target.value })} />
        </label>
      </div>

      {draft && (
        <div className="toolbar">
          <ProductSearch
            onPick={(p) =>
              setX({ ...x, lines: [...x.lines, p.track_serials
                ? { product_id: p.product_id, name: p.name, name_ar: p.name_ar, qty: 0, track_serials: 1, serials: [] }
                : { product_id: p.product_id, name: p.name, name_ar: p.name_ar, qty: 1 }] })
            }
          />
        </div>
      )}

      {x.lines.length > 0 && (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("product")}</th>
                <th className="num">{t("qty")}</th>
                <th>{t("stk_lot")}</th>
                <th>{t("stk_expiry")}</th>
                {draft && <th></th>}
              </tr>
            </thead>
            <tbody>
              {x.lines.map((l, i) => (
                <Fragment key={`${l.product_id}-${i}-${x.lines.length}`}>
                <tr>
                  <td>{label(lang, l)}</td>
                  <td className="num">
                    {l.track_serials ? (
                      qty(draft ? l.serials?.length ?? 0 : l.qty)
                    ) : draft ? (
                      <input
                        className="num"
                        inputMode="decimal"
                        defaultValue={l.qty}
                        onChange={(e) =>
                          setX({ ...x, lines: x.lines.map((m, j) => (j === i ? { ...m, qty: toQty(e.target.value) } : m)) })
                        }
                      />
                    ) : (
                      qty(l.qty)
                    )}
                  </td>
                  <td>{l.lot_code}</td>
                  <td>{l.expiry}</td>
                  {draft && (
                    <td className="actions">
                      <button className="ghost" onClick={() => setX({ ...x, lines: x.lines.filter((_, j) => j !== i) })}>×</button>
                    </td>
                  )}
                </tr>
                {!!l.track_serials && (
                  <tr className="sub">
                    <td colSpan={draft ? 5 : 4}>
                      <SerialCodes line={l} draft={draft}
                        taken={x.lines.flatMap((m, j) => (j === i ? [] : m.serials ?? []))}
                        onChange={(serials) => setX({ ...x, lines: x.lines.map((m, j) => (j === i ? { ...m, serials } : m)) })} />
                    </td>
                  </tr>
                )}
                </Fragment>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="toolbar">
        {draft && (
          <>
            <button onClick={() => run(save, t("stk_saved"))}>{t("save")}</button>
            <button
              className="primary"
              onClick={() =>
                window.confirm(t("stk_confirm_send")) &&
                run(async () => {
                  const tid = await save();
                  await stockApi.sendTransfer(tid);
                  return tid;
                })
              }
            >
              {t("stk_send")}
            </button>
            {currentId > 0 && (
              <>
                <span className="spacer" />
                <button className="ghost" onClick={() => window.confirm(t("stk_confirm_cancel")) && run(() => stockApi.cancelTransfer(currentId))}>
                  {t("stk_cancel_doc")}
                </button>
              </>
            )}
          </>
        )}
        {x.state === "sent" && may && (me.store_id === x.to_store_id || me.role_code === "admin") && (
          <button className="primary" onClick={() => window.confirm(t("stk_confirm_receive")) && run(() => stockApi.receiveTransfer(currentId))}>
            {t("stk_receive")}
          </button>
        )}
        {x.state === "sent" && may && me.store_id !== x.to_store_id && me.role_code !== "admin" && (
          <span className="muted">{t("stk_receive_at_destination")}</span>
        )}
      </div>
    </>
  );
}

// The serials sent on a line: typed or scanned one per line, or picked among those in stock here.
function SerialCodes({ line, draft, taken, onChange }: {
  line: TransferLine;
  draft: boolean;
  taken: string[];
  onChange: (serials: string[]) => void;
}) {
  const { t } = useT();
  const [text, setText] = useState((line.serials ?? []).join("\n"));
  const [inStock, setInStock] = useState<string[]>([]);
  useEffect(() => {
    if (draft) serialApi.available(line.product_id).then((l) => setInStock(l.map((s) => s.code)), () => {});
  }, [draft, line.product_id]);
  const codes = (v: string) => v.split(/\s+/).map((c) => c.trim().toUpperCase()).filter(Boolean);
  const set = (v: string) => {
    setText(v);
    onChange(codes(v));
  };
  if (!draft) return <span className="muted">{t("ser_transfer_pick")} : <span dir="ltr">{(line.serials ?? []).join(", ")}</span></span>;
  const picked = codes(text);
  return (
    <div className="ser-transfer">
      <label>
        {t("ser_transfer_pick")}
        <textarea rows={Math.min(5, Math.max(2, picked.length + 1))} dir="ltr" placeholder={t("ser_scan_here")} value={text}
          onChange={(e) => set(e.target.value)} />
      </label>
      <p className="hint">{t("ser_transfer_hint")} {t("ser_qty_from_codes", { n: picked.length })}</p>
      {inStock.some((c) => !picked.includes(c) && !taken.includes(c)) && (
        <div className="toolbar">
          <span className="muted">{t("ser_pick_in_stock")}</span>
          {inStock.filter((c) => !picked.includes(c) && !taken.includes(c)).map((c) => (
            <button type="button" key={c} onClick={() => set([...picked, c].join("\n"))}>{c}</button>
          ))}
        </div>
      )}
    </div>
  );
}
