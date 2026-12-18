import { FormEvent, Fragment, useEffect, useState } from "react";
import { api, Register, Store } from "../../api";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import NameDialog from "./NameDialog";

// The server names the first register of a new store "Caisse 1": it takes the name in the language of the screen.
// Without a store, the first store (the one made by the first setup).
export async function nameFirstRegister(storeId: number | null, name: string) {
  const regs = await api.listRegisters();
  const store = storeId ?? Math.min(...regs.map((r) => r.store_id));
  const first = regs.find((r) => r.store_id === store && r.name === "Caisse 1");
  if (first && first.name !== name) await api.saveRegister({ ...first, name });
}

const EMPTY: Store = { id: null, name: "", address: "", phone: "", active: true };

export default function Stores() {
  const { t, err } = useT();
  const { refresh } = useAuth();
  const [stores, setStores] = useState<Store[]>([]);
  const [registers, setRegisters] = useState<Register[]>([]);
  const [form, setForm] = useState<Store | null>(null);
  const [error, setError] = useState("");
  // The register being named: a new one of a store, or an existing one.
  const [naming, setNaming] = useState<{ store: Store; register: Register | null } | null>(null);

  const reload = () =>
    Promise.all([api.listStores(), api.listRegisters()])
      .then(([s, r]) => {
        setStores(s);
        setRegisters(r);
      })
      .catch((x) => setError(err(x)));
  useEffect(() => {
    reload();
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

  async function submit(e: FormEvent) {
    e.preventDefault();
    const f = form!;
    const created = await run(async () => {
      const id = await api.saveStore({ ...f, address: f.address?.trim() || null, phone: f.phone?.trim() || null });
      if (f.id === null) await nameFirstRegister(id, t("adm_first_register"));
    });
    if (created) {
      setForm(null);
      refresh();
    }
  }

  // One click: the next "Caisse N" of the store, renamed afterwards if needed.
  function addRegister(s: Store) {
    const regs = registers.filter((r) => r.store_id === s.id);
    const n = Math.max(0, ...regs.map((r) => Number(/(\d+)\s*$/.exec(r.name)?.[1] ?? 0))) + 1;
    run(() => api.saveRegister({ id: null, store_id: s.id!, name: `${t("dev_kind_till")} ${n}`, active: true }));
  }

  function renameRegister(r: Register) {
    setNaming({ store: stores.find((s) => s.id === r.store_id)!, register: r });
  }

  async function saveRegisterName(name: string) {
    const r = naming!.register;
    await api.saveRegister(r ? { id: r.id, store_id: r.store_id, name, active: r.active } : { id: null, store_id: naming!.store.id!, name, active: true });
    await reload();
  }

  const set = <K extends keyof Store>(k: K, v: Store[K]) => setForm((f) => ({ ...f!, [k]: v }));

  return (
    <>
      <div className="toolbar">
        <button className="primary" onClick={() => setForm({ ...EMPTY })}>{t("new")}</button>
      </div>
      {error && <p className="msg error">{error}</p>}

      {form && (
        <form className="card form" onSubmit={submit}>
          <label>
            {t("name")}
            <input required value={form.name} onChange={(e) => set("name", e.target.value)} autoFocus />
          </label>
          <label>
            {t("adm_address")}
            <input value={form.address ?? ""} onChange={(e) => set("address", e.target.value)} />
          </label>
          <label>
            {t("phone")}
            <input value={form.phone ?? ""} onChange={(e) => set("phone", e.target.value)} />
          </label>
          <label className="check">
            <input type="checkbox" checked={form.active} onChange={(e) => set("active", e.target.checked)} />
            {t("adm_active")}
          </label>
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
            <button type="button" className="ghost" onClick={() => setForm(null)}>{t("cancel")}</button>
          </div>
        </form>
      )}

      {stores.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("adm_address")}</th>
                <th>{t("phone")}</th>
                <th>{t("adm_status")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {stores.map((s) => {
                const regs = registers.filter((r) => r.store_id === s.id);
                return (
                  <Fragment key={s.id}>
                    <tr>
                      <td><strong>{s.name}</strong></td>
                      <td>{s.address}</td>
                      <td className="nowrap">{s.phone}</td>
                      <td>
                        <span className={s.active ? "badge ok" : "badge off"}>
                          {s.active ? t("adm_active") : t("adm_inactive")}
                        </span>
                      </td>
                      <td className="actions">
                        <button className="ghost" onClick={() => setForm({ ...s })}>{t("edit")}</button>
                      </td>
                    </tr>
                    <tr className="sub">
                      <td colSpan={5}>
                        <div className="registers">
                          <span className="muted">{t("adm_registers")}</span>
                          {regs.length === 0 && <span className="muted">{t("adm_no_register")}</span>}
                          {regs.map((r) => (
                            <span key={r.id} className={r.active ? "register" : "register off"}>
                              {r.name}
                              <small className="muted">
                                {r.posts?.length ? t("adm_register_posts", { names: r.posts.join(", ") }) : t("adm_register_no_post")}
                              </small>
                              <button className="ghost" onClick={() => renameRegister(r)}>{t("adm_rename")}</button>
                              <button className="ghost" onClick={() => run(() => api.saveRegister({ id: r.id, store_id: r.store_id, name: r.name, active: !r.active }))}>
                                {r.active ? t("adm_deactivate") : t("adm_activate")}
                              </button>
                            </span>
                          ))}
                          <button onClick={() => addRegister(s)}>{t("adm_add_register")}</button>
                        </div>
                      </td>
                    </tr>
                  </Fragment>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {naming && (
        <NameDialog
          title={naming.register ? t("adm_rename_register") : t("adm_add_register")}
          label={t("adm_register_name")}
          initial={naming.register?.name}
          onSave={saveRegisterName}
          onClose={() => setNaming(null)}
        />
      )}
    </>
  );
}
