import { FormEvent, useEffect, useRef, useState } from "react";
import { CountProduct, CountScreen, FoundProduct, InventoryHead, stockApi } from "../../api/stock";
import { useAuth } from "../../auth";
import Icon from "../../components/Icon";
import { useT } from "../../i18n";
import { dateText } from "../purchases/common";
import { deviceName, label, qty, toQty } from "./common";
import { canScan, makeReader } from "./scan";
import "./stock.css";

// The counting screen: made for a phone in the aisle (big buttons, camera), works with a USB scanner too.
// Counters never see the expected quantity here: only what they counted.
export default function Count() {
  const { t, err, lang } = useT();
  const { can } = useAuth();
  const [drafts, setDrafts] = useState<InventoryHead[] | null>(null);
  const [invId, setInvId] = useState<number | null>(() => Number(localStorage.getItem("count_inv")) || null);
  const [screen, setScreen] = useState<CountScreen | null>(null);
  const [zone, setZone] = useState(() => localStorage.getItem("count_zone") ?? "");
  const [quick, setQuick] = useState(() => localStorage.getItem("count_quick") !== "0");
  const [code, setCode] = useState("");
  const [found, setFound] = useState<FoundProduct[]>([]);
  const [product, setProduct] = useState<CountProduct | null>(null);
  const [amount, setAmount] = useState("");
  const [lot, setLot] = useState("");
  const [lotCode, setLotCode] = useState("");
  const [expiry, setExpiry] = useState("");
  const [toast, setToast] = useState<{ text: string; undo: boolean; warn?: boolean } | null>(null);
  const [error, setError] = useState("");
  const [camera, setCamera] = useState(false);
  const scanRef = useRef<HTMLInputElement>(null);
  const qtyRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    stockApi.inventories().then((l) => {
      const open = l.filter((i) => i.state === "draft");
      setDrafts(open);
      if (!open.some((i) => i.id === invId)) setInvId(open[0]?.id ?? null);
    }, (x) => setError(err(x)));
  }, []);
  const refresh = (id = invId) => (id ? stockApi.countScreen(id).then(setScreen, (x) => setError(err(x))) : Promise.resolve());
  useEffect(() => {
    if (invId) localStorage.setItem("count_inv", String(invId));
    setScreen(null);
    refresh();
  }, [invId]);

  // Name search while typing letters; digits are a barcode, sent with Enter (USB scanners end with Enter).
  useEffect(() => {
    const q = code.trim();
    if (q.length < 2 || /^\d+$/.test(q)) return setFound([]);
    let live = true;
    const timer = setTimeout(() => stockApi.countFind(q).then((l) => live && setFound(l), () => {}), 250);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [code]);

  const pickZone = (z: string) => {
    localStorage.setItem("count_zone", z);
    setZone(z);
  };
  const closePanel = () => {
    setProduct(null);
    setAmount("");
    setLot("");
    setLotCode("");
    setExpiry("");
    setTimeout(() => scanRef.current?.focus(), 0);
  };

  async function send(p: Pick<CountProduct, "product_id" | "name" | "name_ar">, n: number, extra: { lot_id?: number | null; lot_code?: string | null; expiry?: string | null } = {}) {
    if (!invId) return;
    try {
      const out = await stockApi.count(invId, { product_id: p.product_id, qty: n, mode: "add", device: deviceName(), zone: zone || null, ...extra });
      const added = t("stk_added", { qty: qty(n), name: label(lang, p), total: qty(out.counted) });
      setToast({ text: out.outside ? `${added} · ${t("stk_added_outside", { shelf: out.shelf ?? "—" })}` : added, undo: true, warn: out.outside });
      setError("");
      closePanel();
      refresh();
    } catch (x) {
      setError(err(x));
    }
  }

  const open = (p: CountProduct) => {
    setProduct(p);
    setAmount(p.qty !== undefined && (p.weighed || !p.by_weight) ? String(p.qty).replace(".", ",") : "");
    setLot(p.lots.length ? String(p.lots[0].lot_id) : "");
    setTimeout(() => qtyRef.current?.select(), 0);
  };

  async function onCode(text: string) {
    const c = text.trim();
    if (!c || !invId) return;
    const shown = found;
    setCode("");
    setFound([]);
    try {
      // A name typed then Enter: not a code, the first article of the list is counted, like the till.
      const p = await stockApi.countLookup(invId, c).catch((x) => {
        if (x === "unknown_code" && shown.length) return null;
        throw x;
      });
      if (!p) return onFind(shown[0]);
      if (p.serial) {
        await stockApi.inventoryScan(invId, p.serial, deviceName(), zone || null);
        setToast({ text: t("ser_counted", { x: p.serial }), undo: true });
        setError("");
        return refresh();
      }
      if (p.track_serials) return setError(t("err_scan_the_serial"));
      // A plain unit article, or a weighed one with a scale label: counted at once in quick mode.
      if (quick && !p.track_lots && (!p.by_weight || p.weighed)) return send(p, p.qty ?? 1);
      open(p);
    } catch (x) {
      setError(err(x));
      setToast(null);
    }
  }

  async function onFind(f: FoundProduct) {
    if (!invId) return;
    setCode("");
    setFound([]);
    try {
      const p = await stockApi.countProduct(invId, f.product_id);
      if (p.track_serials) return setError(t("err_scan_the_serial"));
      open(p);
    } catch (x) {
      setError(err(x));
    }
  }

  function submitPanel(e: FormEvent) {
    e.preventDefault();
    if (!product) return;
    const n = toQty(amount);
    if (!Number.isFinite(n) || n < 0) return setError(t("err_bad_qty"));
    const extra = !product.track_lots
      ? {}
      : lot === "new"
        ? { lot_code: lotCode.trim() || null, expiry: expiry || null }
        : { lot_id: Number(lot) || 0 };
    send(product, Math.round(n * 1000) / 1000, extra);
  }

  async function undo() {
    if (!invId) return;
    try {
      const out = await stockApi.undoCount(invId);
      const last = screen?.mine.find((m) => !m.undone);
      setToast({ text: t("stk_undone_msg", { qty: qty(out.qty), name: last ? label(lang, last as { name: string; name_ar: string | null }) : "" }), undo: false });
      setError("");
      refresh();
    } catch (x) {
      setError(err(x));
    }
  }

  if (drafts === null) return error ? <p className="msg error">{error}</p> : null;
  if (drafts.length === 0) return <p className="empty">{t("stk_count_none")}</p>;

  const kg = !!product?.by_weight || product?.uom === "kg";
  const step = kg ? 0.1 : 1;
  const already = product?.counted.find((c) => String(c.lot_id) === (product.track_lots ? lot : "0"))?.counted;
  const pct = screen && screen.lines ? Math.round((screen.counted / screen.lines) * 100) : 0;

  return (
    <div className="page stock count-page">
      <div className="card count-head">
        {drafts.length > 1 ? (
          <select value={invId ?? ""} onChange={(e) => setInvId(Number(e.target.value))} aria-label={t("stk_count_pick")}>
            {drafts.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}
          </select>
        ) : (
          <strong className="count-title">{drafts[0].name}</strong>
        )}
        {screen && (
          <>
            <div className="count-progress">
              <span className="bar" aria-hidden><span style={{ inlineSize: `${pct}%` }} /></span>
              <span className="muted">{t("stk_progress", { counted: screen.counted, lines: screen.lines })}</span>
            </div>
            {screen.zones.length > 0 && (
              <label className="count-zone">
                <span>{t("stk_count_zone")}</span>
                <select value={zone} onChange={(e) => pickZone(e.target.value)}>
                  <option value="">{t("stk_all_zones")}</option>
                  {screen.zones.map((z) => (
                    <option key={z.shelf} value={z.shelf}>{z.shelf} · {z.counted}/{z.lines}</option>
                  ))}
                </select>
              </label>
            )}
            {screen.blind && !can("stock.inventory_validate") ? <p className="hint">{t("stk_blind_hidden")}</p> : null}
          </>
        )}
      </div>

      <form className="count-scan" onSubmit={(e) => (e.preventDefault(), onCode(code))}>
        <div className="search-box">
          <input ref={scanRef} className="big-input" value={code} autoFocus inputMode="search" enterKeyHint="go"
            placeholder={t("stk_count_scan")} aria-label={t("stk_count_scan")} onChange={(e) => setCode(e.target.value)} />
          {found.length > 0 && (
            <ul className="results">
              {found.map((f) => (
                <li key={f.product_id} onClick={() => onFind(f)}>
                  <span>{label(lang, f)}</span>
                  <span className="muted">{f.barcode}</span>
                  <span />
                </li>
              ))}
            </ul>
          )}
        </div>
        {canScan && (
          <button type="button" className="big camera-btn" onClick={() => setCamera(true)} aria-label={t("stk_camera")}>
            <Icon name="barcode" /> <span className="label">{t("stk_camera")}</span>
          </button>
        )}
      </form>
      <p className="hint">{t("stk_count_search")}</p>
      <label className="check">
        <input type="checkbox" checked={quick} onChange={(e) => (localStorage.setItem("count_quick", e.target.checked ? "1" : "0"), setQuick(e.target.checked))} />
        {t("stk_quick")}
      </label>

      {error && <p className="msg error" role="alert">{error}</p>}
      {toast && (
        <div className={`msg ${toast.warn ? "warn" : "ok"} count-toast`} role="status">
          <span>{toast.text}</span>
          {toast.undo && <button className="small" onClick={undo}>{t("stk_undo")}</button>}
        </div>
      )}

      {product && (
        <form className="card count-panel" onSubmit={submitPanel}>
          <strong className="count-title">{label(lang, product)}</strong>
          {already != null && <span className="muted">{t("stk_already", { qty: qty(already) })}</span>}
          {product.track_lots && (
            <label>
              {t("stk_lot")}
              <select value={lot} onChange={(e) => setLot(e.target.value)}>
                {product.lots.map((l) => (
                  <option key={l.lot_id} value={l.lot_id}>{l.code}{l.expiry ? ` · ${dateText(lang, l.expiry)}` : ""}</option>
                ))}
                <option value="0">{t("stk_lot_none")}</option>
                <option value="new">{t("stk_lot_new")}</option>
              </select>
            </label>
          )}
          {product.track_lots && lot === "new" && (
            <div className="count-row">
              <label>
                {t("stk_lot_code")}
                <input value={lotCode} onChange={(e) => setLotCode(e.target.value)} required />
              </label>
              <label>
                {t("stk_expiry")}
                <input type="date" value={expiry} onChange={(e) => setExpiry(e.target.value)} />
              </label>
            </div>
          )}
          <label>
            {kg ? t("stk_qty_kg") : t("stk_qty_units")}
            <div className="stepper">
              <button type="button" className="big" aria-label="−"
                onClick={() => setAmount(String(Math.max(0, Math.round(((toQty(amount) || 0) - step) * 1000) / 1000)).replace(".", ","))}>−</button>
              <input ref={qtyRef} className="big-input num" inputMode="decimal" value={amount} placeholder={kg ? "0,000" : "0"}
                onChange={(e) => setAmount(e.target.value)} />
              <button type="button" className="big" aria-label="+"
                onClick={() => setAmount(String(Math.round(((toQty(amount) || 0) + step) * 1000) / 1000).replace(".", ","))}>+</button>
            </div>
          </label>
          <div className="count-row">
            <button type="button" className="big ghost" onClick={closePanel}>{t("cancel")}</button>
            <button type="submit" className="big primary">{t("stk_add")}</button>
          </div>
        </form>
      )}

      {screen && screen.recount.length > 0 && (
        <div className="card">
          <h3>{t("stk_f_recount")}</h3>
          <p className="hint">{t("stk_recount_asked", { n: screen.recount.length })}</p>
          <ul className="count-list">
            {screen.recount.map((r) => (
              <li key={`${r.product_id}-${r.lot_id}`}>
                <span>{label(lang, r)}{r.lot_code ? ` · ${r.lot_code}` : ""}</span>
                <span className="muted">{r.shelf}</span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {screen && screen.mine.length > 0 && (
        <div className="card">
          <div className="count-row">
            <h3>{t("stk_mine")}</h3>
            <button className="danger small nowrap" onClick={undo} disabled={!screen.mine.some((m) => !m.undone)}>{t("stk_undo")}</button>
          </div>
          <ul className="count-list">
            {screen.mine.map((m) => (
              <li key={m.id} className={m.undone ? "undone" : ""}>
                <span>{label(lang, m as { name: string; name_ar: string | null })}{m.lot_code ? ` · ${m.lot_code}` : ""}</span>
                <strong className="num">{`\u2066${m.mode === "set" ? "" : "+"}${m.qty.toLocaleString("fr-FR", { maximumFractionDigits: 3 })}${m.uom === "kg" ? " kg" : ""}\u2069`}</strong>
                <span className="muted nowrap">{m.date.slice(11, 16)}</span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {camera && <Camera onCode={(c) => (setCamera(false), onCode(c))} onClose={() => setCamera(false)} />}
    </div>
  );
}

function Camera({ onCode, onClose }: { onCode: (code: string) => void; onClose: () => void }) {
  const { t } = useT();
  const video = useRef<HTMLVideoElement>(null);
  const [error, setError] = useState(false);

  useEffect(() => {
    let stream: MediaStream | null = null;
    let timer = 0;
    let live = true;
    Promise.all([makeReader(), navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" }, audio: false })])
      .then(async ([read, s]) => {
        stream = s;
        if (!live || !video.current) return s.getTracks().forEach((tr) => tr.stop());
        video.current.srcObject = s;
        await video.current.play();
        const tick = async () => {
          if (!live || !video.current) return;
          const hit = await read(video.current);
          if (hit && live) {
            navigator.vibrate?.(60);
            onCode(hit);
          } else timer = window.setTimeout(tick, 200);
        };
        tick();
      })
      .catch(() => setError(true));
    return () => {
      live = false;
      clearTimeout(timer);
      stream?.getTracks().forEach((tr) => tr.stop());
    };
  }, []);

  return (
    <div className="modal-backdrop camera" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        {error ? <p className="msg error">{t("stk_camera_error")}</p> : <video ref={video} playsInline muted />}
        <button className="big" onClick={onClose}>{t("stk_camera_close")}</button>
      </div>
    </div>
  );
}
