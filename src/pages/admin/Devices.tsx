import { FormEvent, useEffect, useState } from "react";
import { api, device, DeviceRow, PostKind, Register, Store } from "../../api";
import { useAuth } from "../../auth";
import { Key, useT } from "../../i18n";

const KINDS: PostKind[] = ["till", "office", "phone", "server"];
const NEW = "new";

// Admin › Postes: the PCs, browsers and phones of the shop, the requests to accept, the register of each till.
export default function Devices() {
  const { t, err, lang } = useT();
  const { can, me } = useAuth();
  const [rows, setRows] = useState<DeviceRow[]>([]);
  const [control, setControl] = useState(false);
  const [autoAccept, setAutoAccept] = useState(false);
  const [stores, setStores] = useState<Store[]>([]);
  const [registers, setRegisters] = useState<Register[]>([]);
  const [form, setForm] = useState<(DeviceRow & { approve: boolean; new_register: string }) | null>(null);
  const [error, setError] = useState("");
  const thisPost = device.id();

  const reload = () =>
    api.deviceList().then(
      (d) => {
        setRows(d.devices);
        setControl(d.control);
        setAutoAccept(d.auto_accept);
      },
      (x) => setError(err(x)),
    );
  useEffect(() => {
    reload();
    api.listStores().then(setStores, () => setStores(me.stores.map((s) => ({ ...s, address: null, phone: null, active: true }))));
    api.listRegisters().then(setRegisters, () => {});
    // New requests show up without reloading the page.
    const timer = setInterval(reload, 5000);
    return () => clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function run(action: () => Promise<unknown>) {
    try {
      await action();
      setError("");
      await reload();
      return true;
    } catch (x) {
      setError(err(x));
      return false;
    }
  }

  function edit(d: DeviceRow, approve: boolean) {
    const store_id = d.store_id ?? me.store_id ?? stores.find((s) => s.active)?.id ?? null;
    setForm({ ...d, store_id, approve, new_register: "" });
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    const f = form!;
    const creating = f.register_id === null && f.new_register.trim() !== "";
    const ok = await run(() =>
      api.deviceSave({
        id: f.id, name: f.name, kind: f.kind, store_id: f.store_id, register_id: creating ? null : f.register_id,
        approve: f.approve, new_register: creating ? f.new_register.trim() : null,
      }),
    );
    if (ok) {
      setForm(null);
      api.listRegisters().then(setRegisters, () => {});
    }
  }

  const set = <K extends keyof NonNullable<typeof form>>(k: K, v: NonNullable<typeof form>[K]) =>
    setForm((f) => ({ ...f!, [k]: v }));
  const withTill = (k: PostKind) => k === "till" || k === "server";
  const storeRegs = registers.filter((r) => r.store_id === form?.store_id && r.active);
  const nextRegister = () => {
    const n = Math.max(0, ...storeRegs.map((r) => Number(/(\d+)\s*$/.exec(r.name)?.[1] ?? 0))) + 1;
    return `${t("dev_kind_till")} ${n}`;
  };
  const when = (d: string | null) => {
    if (!d) return "—";
    const v = new Date(d.replace(" ", "T"));
    return isNaN(v.getTime()) ? d : v.toLocaleString(lang === "ar" ? "ar-DZ" : "fr-FR");
  };
  const pending = rows.filter((r) => r.status === "pending").length;

  return (
    <>
      <div className="card form devices-settings">
        <label className="check">
          <input type="checkbox" checked={control} disabled={!can("admin.settings")}
            onChange={(e) => (setControl(e.target.checked), run(() => api.deviceSettings({ control: e.target.checked })))} />
          {t("dev_control")}
        </label>
        <p className="help">{t("dev_control_help")}</p>
        <label className="check">
          <input type="checkbox" checked={autoAccept} disabled={!can("admin.settings")}
            onChange={(e) => (setAutoAccept(e.target.checked), run(() => api.deviceSettings({ auto_accept: e.target.checked })))} />
          {t("dev_auto_accept")}
        </label>
        <p className="help">{t("dev_auto_accept_help")}</p>
        {!can("admin.settings") && <p className="help">{t("dev_settings_admin_only")}</p>}
      </div>
      {pending > 0 && <p className="msg warn">{t("dev_pending_count", { n: pending })}</p>}
      {error && <p className="msg error">{error}</p>}

      {form && (
        <form className="card form" onSubmit={submit}>
          <h3 className="help">{t(form.approve ? "dev_approve_title" : "dev_edit_title", { name: form.name })}</h3>
          <label>
            {t("name")}
            <input required autoFocus value={form.name} maxLength={60} onChange={(e) => set("name", e.target.value)} />
          </label>
          <label>
            {t("dev_kind")}
            <select value={form.kind}
              onChange={(e) => {
                const kind = e.target.value as PostKind;
                setForm((f) => ({ ...f!, kind, register_id: withTill(kind) ? f!.register_id : null, new_register: "" }));
              }}>
              {KINDS.map((k) => <option key={k} value={k}>{t(`dev_kind_${k}` as Key)}</option>)}
            </select>
          </label>
          <label>
            {t("dev_store")}
            <select value={form.store_id ?? ""}
              onChange={(e) => setForm((f) => ({ ...f!, store_id: e.target.value ? Number(e.target.value) : null, register_id: null }))}>
              <option value="">—</option>
              {stores.filter((s) => s.active).map((s) => <option key={s.id} value={s.id!}>{s.name}</option>)}
            </select>
          </label>
          {withTill(form.kind) ? (
            <label>
              {t("dev_register")}
              <select value={form.register_id ?? (form.new_register ? NEW : "")}
                onChange={(e) => {
                  const v = e.target.value;
                  setForm((f) => ({ ...f!, register_id: v && v !== NEW ? Number(v) : null, new_register: v === NEW ? nextRegister() : "" }));
                }}>
                <option value="">{t("dev_no_register")}</option>
                {storeRegs.map((r) => (
                  <option key={r.id} value={r.id!}>
                    {r.name}{r.posts?.length ? ` (${r.posts.join(", ")})` : ""}
                  </option>
                ))}
                {form.store_id && <option value={NEW}>{t("dev_new_register")}</option>}
              </select>
            </label>
          ) : (
            <p className="help">{t("dev_office_no_till")}</p>
          )}
          {form.new_register !== "" && form.register_id === null && (
            <label>
              {t("dev_new_register_name")}
              <input required value={form.new_register} onChange={(e) => set("new_register", e.target.value)} />
            </label>
          )}
          <div className="form-actions">
            <button type="submit" className="primary">{form.approve ? t("dev_approve") : t("save")}</button>
            <button type="button" className="ghost" onClick={() => setForm(null)}>{t("cancel")}</button>
          </div>
        </form>
      )}

      {rows.length === 0 ? (
        <p className="empty">{t("dev_none")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table devices">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("adm_status")}</th>
                <th>{t("dev_kind")}</th>
                <th>{t("dev_store")} · {t("dev_register")}</th>
                <th>{t("dev_last_seen")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {rows.map((d) => (
                <tr key={d.id} className={d.status === "pending" ? "pending" : d.status === "revoked" ? "off" : ""}>
                  <td>
                    <strong>{d.name}</strong>
                    {d.id === thisPost && <span className="badge ok">{t("dev_this_post")}</span>}
                    {d.status === "pending" && (
                      <div className="muted">{t("dev_code_short")} <bdi dir="ltr" className="code">{d.pairing_code}</bdi></div>
                    )}
                    {d.open_session && <div className="muted">{t("dev_open_session", { x: d.open_session })}</div>}
                  </td>
                  <td className="nowrap">
                    <span className={d.status === "approved" ? "badge ok" : d.status === "pending" ? "badge warn" : "badge danger"}>
                      {t(`dev_status_${d.status}` as Key)}
                    </span>
                    {d.status !== "revoked" && (
                      <span className={d.online ? "badge ok" : "badge off"}>{t(d.online ? "dev_online" : "dev_offline")}</span>
                    )}
                  </td>
                  <td>{t(`dev_kind_${d.kind}` as Key)}</td>
                  <td>
                    {d.store ?? "—"}
                    <div className="muted">{d.register ?? t("dev_no_register")}</div>
                  </td>
                  <td>
                    <span className="nowrap">{when(d.last_seen)}</span>
                    <div className="muted nowrap" title={`${t("dev_ip")} · ${t("dev_version")}`}>
                      <bdi dir="ltr">{d.last_ip ?? "—"}</bdi> · <bdi dir="ltr">{d.version ?? "—"}</bdi>
                    </div>
                  </td>
                  <td className="actions">
                    {d.status === "approved" ? (
                      <button className="ghost" onClick={() => edit(d, false)}>{t("edit")}</button>
                    ) : (
                      <button className="primary" onClick={() => edit(d, true)}>
                        {d.status === "pending" ? t("dev_approve") : t("dev_reapprove")}
                      </button>
                    )}
                    {d.id !== thisPost && d.status !== "revoked" && (
                      <button className="ghost"
                        onClick={() => window.confirm(t("dev_confirm_revoke", { name: d.name })) && run(() => api.deviceRevoke(d.id))}>
                        {t("dev_revoke")}
                      </button>
                    )}
                    {d.id !== thisPost && (
                      <button className="ghost"
                        onClick={() => window.confirm(t("dev_confirm_forget", { name: d.name })) && run(() => api.deviceForget(d.id))}>
                        {t("dev_forget")}
                      </button>
                    )}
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
