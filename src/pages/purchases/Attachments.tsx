import { useEffect, useRef, useState } from "react";
import { Attachment, stockApi } from "../../api/stock";
import { useT } from "../../i18n";
import { dateText } from "./common";

const MAX_BYTES = 3 * 1024 * 1024;
const MAX_SIDE = 1600;

function readAsDataUrl(file: Blob): Promise<string> {
  return new Promise((ok, ko) => {
    const reader = new FileReader();
    reader.onload = () => ok(String(reader.result));
    reader.onerror = () => ko("bad_file");
    reader.readAsDataURL(file);
  });
}

// Photos are made smaller on this computer (longest side 1 600 px, JPEG) before they are sent; PDF files go as they are.
async function prepare(file: File): Promise<{ name: string; data: string }> {
  if (file.type === "application/pdf") {
    if (file.size > MAX_BYTES) throw "file_too_big";
    return { name: file.name, data: await readAsDataUrl(file) };
  }
  if (file.type !== "image/jpeg" && file.type !== "image/png") throw "bad_file";
  const url = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((ok, ko) => {
      const i = new Image();
      i.onload = () => ok(i);
      i.onerror = () => ko("bad_file");
      i.src = url;
    });
    const scale = Math.min(1, MAX_SIDE / Math.max(img.naturalWidth, img.naturalHeight));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(img.naturalWidth * scale));
    canvas.height = Math.max(1, Math.round(img.naturalHeight * scale));
    const ctx = canvas.getContext("2d")!;
    // Paper is white: a transparent PNG must not turn black in JPEG.
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const data = canvas.toDataURL("image/jpeg", 0.85);
    if (data.length * 0.75 > MAX_BYTES) throw "file_too_big";
    return { name: file.name.replace(/\.(png|jpe?g)$/i, "") + ".jpg", data };
  } finally {
    URL.revokeObjectURL(url);
  }
}

function sizeText(n: number) {
  return n >= 1024 * 1024 ? `⁦${(n / 1024 / 1024).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} Mo⁩` : `⁦${Math.max(1, Math.round(n / 1024))} Ko⁩`;
}

async function toBlobUrl(dataUrl: string) {
  return URL.createObjectURL(await (await fetch(dataUrl)).blob());
}

export function download(name: string, url: string) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
}

// The scans of the paper invoice of a receipt (or of all receipts of a supplier when `withReceipt`).
export default function Attachments({
  items,
  receiptId,
  canAdd,
  canRemove,
  withReceipt,
  onChange,
  onOpenReceipt,
}: {
  items: Attachment[];
  receiptId?: number;
  canAdd?: boolean;
  canRemove?: boolean;
  withReceipt?: boolean;
  onChange?: () => void;
  onOpenReceipt?: (id: number) => void;
}) {
  const { t, err, lang } = useT();
  const input = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [open, setOpen] = useState<Attachment | null>(null);

  async function add(files: FileList | null) {
    if (!files?.length || receiptId === undefined) return;
    setBusy(true);
    setError("");
    try {
      for (const f of Array.from(files)) {
        const { name, data } = await prepare(f);
        await stockApi.attach(receiptId, name, data);
      }
    } catch (x) {
      setError(err(x));
    }
    setBusy(false);
    if (input.current) input.current.value = "";
    onChange?.();
  }

  return (
    <div className="att">
      {error && <p className="msg error">{error}</p>}
      {items.length === 0 && !canAdd && <p className="muted">{t("pur_att_none")}</p>}
      {(items.length > 0 || canAdd) && (
        <ul className="att-list">
          {items.map((a) => (
            <li key={a.id}>
              <button type="button" className="att-item" onClick={() => setOpen(a)} title={t("pur_att_view")}>
                <span className={`att-kind ${a.mime === "application/pdf" ? "pdf" : "img"}`}>{a.mime === "application/pdf" ? "PDF" : "IMG"}</span>
                <span className="att-text">
                  <strong>{a.name}</strong>
                  <span className="muted">
                    {sizeText(a.size)} · {dateText(lang, a.created, true)}
                    {withReceipt && ` · ${t("pur_kind_receipt", { n: a.receipt_id })}${a.invoice_number ? ` · ${a.invoice_number}` : ""}`}
                  </span>
                </span>
              </button>
              {withReceipt && onOpenReceipt && (
                <button type="button" className="ghost" onClick={() => onOpenReceipt(a.receipt_id)}>{t("pur_view")}</button>
              )}
              {canRemove && (
                <button
                  type="button"
                  className="ghost"
                  aria-label={t("stk_remove")}
                  title={t("stk_remove")}
                  onClick={() => window.confirm(t("pur_att_confirm_remove", { x: a.name })) && stockApi.removeAttachment(a.id).then(onChange, (x) => setError(err(x)))}
                >
                  ×
                </button>
              )}
            </li>
          ))}
          {canAdd && (
            <li className="att-add">
              <button type="button" disabled={busy} onClick={() => input.current?.click()}>
                {busy ? t("pur_att_sending") : t("pur_att_add")}
              </button>
              <span className="hint">{t("pur_att_hint")}</span>
              <input ref={input} type="file" hidden multiple accept="image/jpeg,image/png,application/pdf" onChange={(e) => add(e.target.files)} />
            </li>
          )}
        </ul>
      )}
      {open && <Viewer a={open} onClose={() => setOpen(null)} />}
    </div>
  );
}

function Viewer({ a, onClose }: { a: Attachment; onClose: () => void }) {
  const { t, err } = useT();
  const [url, setUrl] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    let live = true;
    let made = "";
    stockApi.attachment(a.id).then(
      async (f) => {
        made = await toBlobUrl(f.data);
        if (live) setUrl(made);
        else URL.revokeObjectURL(made);
      },
      (x) => setError(err(x)),
    );
    return () => {
      live = false;
      if (made) URL.revokeObjectURL(made);
    };
  }, [a.id]);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal att-viewer" role="dialog" aria-modal="true" aria-label={a.name} onClick={(e) => e.stopPropagation()}>
        <div className="att-viewer-head">
          <h2>{a.name}</h2>
          <span className="spacer" />
          <button disabled={!url} onClick={() => download(a.name, url)}>{t("pur_att_download")}</button>
          <button className="ghost" onClick={onClose}>{t("pur_close")}</button>
        </div>
        {error && <p className="msg error">{error}</p>}
        <div className="att-viewer-body">
          {url && (a.mime === "application/pdf" ? <iframe src={url} title={a.name} /> : <img src={url} alt={a.name} />)}
        </div>
      </div>
    </div>
  );
}
