import { useEffect, useRef, useState } from "react";
import { useAuth } from "../auth";
import { Key, useT } from "../i18n";
import Icon from "./Icon";
import SecretDialog from "./SecretDialog";

// The user chip of the top bar opens the account menu: own password, own PIN, sign out.
export default function UserMenu() {
  const { t } = useT();
  const { me, logout } = useAuth();
  const [open, setOpen] = useState(false);
  const [dialog, setDialog] = useState<"password" | "pin" | null>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    window.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);

  const pick = (k: "password" | "pin") => {
    setOpen(false);
    setDialog(k);
  };

  return (
    <div className="user-menu" ref={box}>
      <button type="button" className="who" aria-haspopup="menu" aria-expanded={open} title={t("me_menu")}
        onClick={() => setOpen(!open)}>
        <span className="avatar">{me.name.trim().charAt(0).toUpperCase()}</span>
        <span className="who-text">
          <strong>{me.name}</strong>
          <span className="muted">{me.role_code ? t(`role_${me.role_code}` as Key) : me.role_name}</span>
        </span>
      </button>
      {open && (
        <div className="menu" role="menu">
          <div className="menu-head">
            <strong>{me.name}</strong>
            <span className="muted">{me.role_code ? t(`role_${me.role_code}` as Key) : me.role_name}</span>
          </div>
          <button type="button" role="menuitem" onClick={() => pick("password")}>
            <Icon name="key" size={18} /> {t("me_change_password")}
          </button>
          <button type="button" role="menuitem" onClick={() => pick("pin")}>
            <Icon name="pin" size={18} /> {t("me_change_pin")}
          </button>
          <hr />
          <button type="button" role="menuitem" className="danger" onClick={logout}>
            <Icon name="logout" size={18} /> {t("logout")}
          </button>
        </div>
      )}
      {dialog && <SecretDialog kind={dialog} onClose={() => setDialog(null)} />}
    </div>
  );
}
