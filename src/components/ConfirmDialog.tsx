import { AlertTriangle } from "lucide-react";
import { useState } from "react";
import { useAppStore } from "../stores/appStore";
import { Modal } from "./Modal";

export function ConfirmDialog() {
  const confirm = useAppStore((s) => s.confirm);
  const closeConfirm = useAppStore((s) => s.closeConfirm);
  const [busy, setBusy] = useState(false);

  if (!confirm) return null;

  const handleConfirm = async () => {
    setBusy(true);
    try {
      await confirm.onConfirm();
    } finally {
      setBusy(false);
      closeConfirm();
    }
  };

  return (
    <Modal
      open
      onClose={() => !busy && closeConfirm()}
      title={confirm.title}
      icon={<AlertTriangle size={16} strokeWidth={1.5} />}
      iconTone={confirm.danger ? "danger" : "accent"}
      widthClass="max-w-md"
      footer={
        <>
          <button type="button" className="btn-secondary" onClick={closeConfirm} disabled={busy}>
            {confirm.cancelLabel ?? "Cancel"}
          </button>
          <button
            type="button"
            className={confirm.danger ? "btn-danger" : "btn-primary"}
            onClick={handleConfirm}
            disabled={busy}
          >
            {busy ? "Working…" : confirm.confirmLabel ?? "Confirm"}
          </button>
        </>
      }
    >
      <p className="text-[12.5px] leading-relaxed text-ink-mid">{confirm.message}</p>
    </Modal>
  );
}
