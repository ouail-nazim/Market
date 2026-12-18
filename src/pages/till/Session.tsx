import { useState } from "react";
import { Report, tillApi, TillState } from "../../api/till";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { CashCount, Modal, toCounts } from "./common";
import { PrintArea, printSoon, ReportPaper } from "./Print";

export function OpenSession({ state, onOpened }: { state: TillState; onOpened: () => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  // A post bound to a register opens that one only.
  const bound = state.post?.register_id ?? null;
  const registers = bound ? state.registers.filter((r) => r.id === bound) : state.registers;
  const free = registers.filter((r) => !r.busy_by);
  const [registerId, setRegisterId] = useState<number | null>(bound ?? (free.length === 1 ? free[0].id : null));
  const [counts, setCounts] = useState<Record<number, number>>({});
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [z, setZ] = useState<Report | null>(null);
  const picked = state.registers.find((r) => r.id === registerId);
  const takeOver = !!picked?.busy_by;

  async function open() {
    setBusy(true);
    setError("");
    try {
      if (takeOver) {
        setZ((await tillApi.takeOver(registerId!, toCounts(counts))).z);
      } else {
        await tillApi.openSession(registerId!, toCounts(counts));
        onOpened();
      }
    } catch (e) {
      setError(err(e));
    }
    setBusy(false);
  }

  if (z) return <ReportScreen report={z} onDone={onOpened} />;

  return (
    <div className="till-session card">
      <h1>{t("till_open_title")}</h1>
      <p className="muted">{t("till_open_intro")}</p>
      {state.post && <p className="msg">{t("till_post", { name: state.post.name })}
        {state.post.register && <> · {t("till_post_register", { register: state.post.register.name })}</>}</p>}
      {registers.length === 0 && <p className="msg error">{t("till_no_register")}</p>}
      {registers.length > 0 && free.length === 0 && !takeOver && <p className="msg">{t("till_all_busy")}</p>}
      <div className="register-tiles">
        {registers.map((r) => (
          <button
            key={r.id}
            className={registerId === r.id ? "primary" : r.busy_by ? "busy" : ""}
            onClick={() => setRegisterId(r.id)}
          >
            <strong>{r.name}</strong>
            {r.busy_by && <small>{t("till_busy_by", { name: r.busy_by })}</small>}
            {r.open_on && <small>{t("till_open_on", { post: r.open_on })}</small>}
          </button>
        ))}
      </div>
      {takeOver && picked!.open_on && <p className="msg warn">{t("err_register_busy_on", { x: picked!.open_on })}</p>}
      {takeOver && <p className="msg warn">{t("till_take_over_intro", { name: picked!.busy_by! })}</p>}
      {takeOver && picked!.in_use && <p className="msg warn">{t("till_take_over_in_use", { name: picked!.busy_by! })}</p>}
      <h2>{takeOver ? t("till_take_over_count") : t("till_float")}</h2>
      <CashCount denominations={state.denominations} counts={counts} onChange={setCounts}
        onSubmit={() => !busy && registerId && allowed("pos.session") && open()} />
      {error && <p className="msg error">{error}</p>}
      {!allowed("pos.session") ? (
        <p className="msg error">{t("till_no_permission")}</p>
      ) : (
        !registerId && free.length > 0 && <p className="msg">{t("till_pick_register")}</p>
      )}
      <button className="primary big" disabled={busy || !registerId || !allowed("pos.session")} onClick={open}>
        {takeOver ? t("till_take_over") : t("till_open")}
      </button>
    </div>
  );
}

// Blind close: the expected amount is shown only on the Z report, after closing.
export function CloseSession({
  denominations,
  onClosed,
  onClose,
}: {
  denominations: number[];
  onClosed: (z: Report) => void;
  onClose: () => void;
}) {
  const { t, err } = useT();
  const [counts, setCounts] = useState<Record<number, number>>({});
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function close() {
    setBusy(true);
    try {
      onClosed(await tillApi.closeSession(toCounts(counts)));
    } catch (e) {
      setError(err(e));
    }
    setBusy(false);
  }

  return (
    <Modal title={t("till_close_title")} onClose={onClose} wide>
      <p className="muted">{t("till_close_intro")}</p>
      <CashCount denominations={denominations} counts={counts} onChange={setCounts} onSubmit={() => !busy && close()} />
      {error && <p className="msg error">{error}</p>}
      <button className="primary big" disabled={busy} onClick={close}>
        {t("till_close_do")}
      </button>
    </Modal>
  );
}

export function ReportScreen({ report, onDone }: { report: Report; onDone: () => void }) {
  const { t } = useT();
  return (
    <div className="till-report">
      <div className="toolbar">
        <button className="primary" onClick={printSoon}>
          {t("till_print")}
        </button>
        <button onClick={onDone}>{t("till_back_to_till")}</button>
      </div>
      <ReportPaper report={report} />
      <PrintArea report={report} />
    </div>
  );
}
