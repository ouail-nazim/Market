import { useState } from "react";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import Detail from "./Detail";
import Form from "./Form";
import List from "./List";
import "./reservations.css";

type View = { kind: "list" } | { kind: "form"; id: number | null } | { kind: "detail"; id: number };

// Reservations and customer orders: goods put aside or ordered for a customer, with a deposit.
export default function Reservations() {
  const { t } = useT();
  const { allowed } = useAuth();
  const [view, setView] = useState<View>({ kind: "list" });
  if (!allowed("reservation.view") && !allowed("reservation.edit")) return <p className="empty">{t("err_forbidden")}</p>;
  return (
    <div className="page res">
      {view.kind === "list" && <List onOpen={(id) => setView({ kind: "detail", id })} onNew={() => setView({ kind: "form", id: null })} />}
      {view.kind === "form" && (
        <Form
          key={view.id ?? "new"}
          id={view.id}
          onBack={() => setView(view.id ? { kind: "detail", id: view.id } : { kind: "list" })}
          onSaved={(id) => setView({ kind: "detail", id })}
        />
      )}
      {view.kind === "detail" && (
        <Detail key={view.id} id={view.id} onBack={() => setView({ kind: "list" })} onEdit={() => setView({ kind: "form", id: view.id })} />
      )}
    </div>
  );
}
