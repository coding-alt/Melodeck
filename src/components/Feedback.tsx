import { AlertTriangle, CheckCircle2, X } from "lucide-react";
import { useAppStore } from "../store/appStore";

export function Snackbar() {
  const snackbar = useAppStore((state) => state.snackbar);
  const dismiss = useAppStore((state) => state.dismissSnackbar);
  if (!snackbar) return null;
  return (
    <div className="snackbar" role="status" aria-live="polite">
      <CheckCircle2 size={18} />
      <span>{snackbar.message}</span>
      {snackbar.actionLabel && snackbar.action && (
        <button
          type="button"
          onClick={() => {
            snackbar.action?.();
            dismiss();
          }}
        >
          {snackbar.actionLabel}
        </button>
      )}
      <button type="button" className="snackbar__close" onClick={dismiss} aria-label="关闭提示">
        <X size={16} />
      </button>
    </div>
  );
}

export function ConfirmDialog() {
  const confirm = useAppStore((state) => state.confirm);
  const accept = useAppStore((state) => state.acceptConfirm);
  const cancel = useAppStore((state) => state.cancelConfirm);
  if (!confirm) return null;
  return (
    <div className="modal-layer modal-layer--confirm" role="presentation" onMouseDown={(event) => event.target === event.currentTarget && cancel()}>
      <section className="confirm-dialog" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title">
        <div className={`confirm-dialog__icon ${confirm.danger ? "is-danger" : ""}`}>
          <AlertTriangle size={22} />
        </div>
        <div className="confirm-dialog__copy">
          <h2 id="confirm-title">{confirm.title}</h2>
          <p>{confirm.body}</p>
        </div>
        <div className="confirm-dialog__actions">
          <button type="button" className="m3-button m3-button--text" onClick={cancel} autoFocus>
            取消
          </button>
          <button type="button" className={`m3-button ${confirm.danger ? "m3-button--danger" : "m3-button--filled"}`} onClick={() => void accept()}>
            {confirm.confirmLabel}
          </button>
        </div>
      </section>
    </div>
  );
}
