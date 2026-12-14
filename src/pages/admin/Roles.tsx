import { FormEvent, Fragment, useEffect, useState } from "react";
import { api, PermissionValue, Role } from "../../api";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { hasKey, useRoleName } from "./Admin";
import NameDialog from "./NameDialog";

const GROUPS = ["pos", "cash", "customer", "stock", "product", "report", "admin"];
const VALUES: PermissionValue[] = ["yes", "approval", "no"];

type Edits = Record<number, Record<string, PermissionValue>>;

export default function Roles() {
  const { t, err } = useT();
  const { me, refresh } = useAuth();
  const roleName = useRoleName();
  const [roles, setRoles] = useState<Role[]>([]);
  const [actions, setActions] = useState<string[]>([]);
  const [edits, setEdits] = useState<Edits>({});
  const [newName, setNewName] = useState("");
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [renaming, setRenaming] = useState<Role | null>(null);

  const reload = () =>
    api
      .listRoles()
      .then((r) => {
        setRoles(r.roles);
        setActions(r.actions);
      })
      .catch((x) => setError(err(x)));
  useEffect(() => {
    reload();
  }, []);

  const label = (prefix: string, k: string) => (hasKey(k) ? t(k) : prefix);
  const groups = [...GROUPS, ...new Set(actions.map((a) => a.split(".")[0]).filter((p) => !GROUPS.includes(p)))]
    .map((p) => ({ prefix: p, actions: actions.filter((a) => a.split(".")[0] === p) }))
    .filter((g) => g.actions.length > 0);

  const isAdmin = (r: Role) => r.code === "admin";
  const value = (r: Role, a: string): PermissionValue =>
    isAdmin(r) ? "yes" : edits[r.id]?.[a] ?? r.permissions[a] ?? "no";
  const dirty = (r: Role) => Object.keys(edits[r.id] ?? {}).length > 0;

  function change(r: Role, a: string, v: PermissionValue) {
    setOk("");
    setEdits((e) => {
      const role = { ...e[r.id], [a]: v };
      if ((r.permissions[a] ?? "no") === v) delete role[a];
      return { ...e, [r.id]: role };
    });
  }

  // Saves the role with its pending changes; throws the error.
  async function persist(r: Role, name: string) {
    // Only the rights the server knows: a right it no longer has may stay in an old database.
    const all = { ...r.permissions, ...edits[r.id] };
    const permissions = Object.fromEntries(Object.entries(all).filter(([a]) => actions.includes(a)));
    await api.saveRole({ id: r.id, name, permissions });
    setEdits(({ [r.id]: _, ...rest }) => rest);
    setError("");
    setOk(t("adm_saved"));
    await reload();
    if ((r.code && r.code === me.role_code) || r.name === me.role_name) await refresh();
  }

  async function save(r: Role) {
    try {
      await persist(r, r.name);
    } catch (x) {
      setError(err(x));
    }
  }

  async function create(e: FormEvent) {
    e.preventDefault();
    const name = newName.trim();
    if (!name) return;
    try {
      await api.saveRole({ id: null, name, permissions: {} });
      setNewName("");
      setError("");
      reload();
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <>
      <form className="toolbar" onSubmit={create}>
        <input placeholder={t("adm_role_name")} value={newName} onChange={(e) => setNewName(e.target.value)} />
        <button type="submit" className="primary" disabled={!newName.trim()}>{t("adm_new_role")}</button>
      </form>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      <div className="matrix-wrap">
        <table className="table matrix">
          <thead>
            <tr>
              <th>{t("adm_permission")}</th>
              {roles.map((r) => (
                <th key={r.id} className="role">
                  <div className="role-head">
                    <span>{roleName(r)}</span>
                    {isAdmin(r) ? (
                      <span className="note muted">{t("adm_admin_note")}</span>
                    ) : (
                      <>
                        {dirty(r) && <span className="badge warn">{t("adm_unsaved")}</span>}
                        <div className="actions">
                          <button className="primary" disabled={!dirty(r)} onClick={() => save(r)}>
                            {t("save")}
                          </button>{" "}
                          {!r.system && (
                            <button className="ghost" onClick={() => setRenaming(r)}>{t("adm_rename")}</button>
                          )}
                        </div>
                      </>
                    )}
                  </div>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {groups.map((g) => (
              <Fragment key={g.prefix}>
                <tr className="group">
                  <th colSpan={roles.length + 1}>{label(g.prefix, `perm_group_${g.prefix}`)}</th>
                </tr>
                {g.actions.map((a) => (
                  <tr key={a}>
                    <td>{label(a, `perm_${a.replace(/\./g, "_")}`)}</td>
                    {roles.map((r) => {
                      const v = value(r, a);
                      return (
                        <td key={r.id} className="cell">
                          <select
                            className={`v-${v}${edits[r.id]?.[a] ? " dirty" : ""}`}
                            value={v}
                            disabled={isAdmin(r)}
                            onChange={(e) => change(r, a, e.target.value as PermissionValue)}
                          >
                            {VALUES.map((o) => (
                              <option key={o} value={o}>{t(`perm_${o}`)}</option>
                            ))}
                          </select>
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </Fragment>
            ))}
          </tbody>
        </table>
      </div>
      {renaming && (
        <NameDialog
          title={t("adm_rename_role")}
          label={t("adm_role_name")}
          initial={renaming.name}
          onSave={(name) => persist(renaming, name)}
          onClose={() => setRenaming(null)}
        />
      )}
    </>
  );
}
