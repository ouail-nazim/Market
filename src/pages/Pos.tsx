import { useEffect, useState } from "react";
import { Report, tillApi, TillState } from "../api/till";
import { useT } from "../i18n";
import { CloseSession, OpenSession, ReportScreen } from "./till/Session";
import Till from "./till/Till";
import "./till/till.css";

// No sale outside an open cash session: open one first, the Z report shows after closing.
export default function Pos() {
  const { t, err } = useT();
  const [state, setState] = useState<TillState | null>(null);
  const [z, setZ] = useState<Report | null>(null);
  const [error, setError] = useState("");
  const [closing, setClosing] = useState(false);

  const reload = () => tillApi.state().then(setState, (e) => setError(err(e)));
  useEffect(() => {
    reload();
  }, []);

  if (error) return <p className="msg error">{error}</p>;
  if (z) return <ReportScreen report={z} onDone={() => setZ(null)} />;
  if (!state) return <p className="empty">{t("till_loading")}</p>;
  if (state.post && !state.post.has_till)
    return (
      <div className="till-session card">
        <h1>{t("till_no_till_title")}</h1>
        <p className="muted">{t("till_no_till_intro")}</p>
      </div>
    );
  if (!state.session) return <OpenSession state={state} onOpened={reload} />;
  // The cashier's till runs on another post: sell there, or count and close it from here.
  const s = state.session;
  const p = state.post;
  const onOtherPost = !!(p && s.post_id && s.post_name && s.post_id !== p.id && p.register_id !== s.register_id);
  // Opened before this post was bound to its register: close it here, then open the post's own.
  const otherRegister = !!(p?.register && p.register_id !== s.register_id);
  if (onOtherPost || otherRegister)
    return (
      <div className="till-session card">
        <h1>{t(onOtherPost ? "till_elsewhere_title" : "till_other_register_title")}</h1>
        <p className="msg warn">
          {onOtherPost
            ? t("till_elsewhere_intro", { register: s.register, post: s.post_name! })
            : t("till_other_register_intro", { register: s.register, mine: p!.register!.name })}
        </p>
        <button className="primary big" onClick={() => setClosing(true)}>{t("till_close_title")}</button>
        {closing && (
          <CloseSession denominations={state.denominations} onClose={() => setClosing(false)}
            onClosed={(report) => (setClosing(false), setZ(report), reload())} />
        )}
      </div>
    );
  return <Till session={s} denominations={state.denominations} onClosed={(report) => (setZ(report), reload())} />;
}
