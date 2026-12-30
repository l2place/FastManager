import { Power, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import { Modal } from "./Modal";

/** Explicit confirmation before the OS shutdown command is issued. */
export function ShutdownPrompt() {
  const prompt = useAppStore((s) => s.shutdownPrompt);
  const setPrompt = useAppStore((s) => s.setShutdownPrompt);
  const pushToast = useAppStore((s) => s.pushToast);
  const refreshMeta = useAppStore((s) => s.refreshMeta);
  const [now, setNow] = useState(Date.now());
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!prompt) return;
    const t = setInterval(() => setNow(Date.now()), 250);
    return () => clearInterval(t);
  }, [prompt]);

  if (!prompt) return null;
  const remaining = Math.max(0, Math.ceil((prompt.deadlineMs - now) / 1000));

  const confirm = async () => {
    setBusy(true);
    try {
      const msg = await api.confirmShutdown();
      pushToast("info", "Shutdown scheduled", msg);
      setPrompt(null);
      await refreshMeta();
    } catch (e) {
      pushToast("error", "Shutdown failed", e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const cancel = async () => {
    setBusy(true);
    try {
      await api.cancelShutdown();
      pushToast("info", "Auto-shutdown cancelled");
    } catch {
      // even if the OS had nothing pending, the prompt closes
    } finally {
      setBusy(false);
      setPrompt(null);
      await refreshMeta();
    }
  };

  return (
    <Modal
      open
      onClose={() => !busy && cancel()}
      title="All downloads finished"
      subtitle={`${prompt.completed} task(s) completed — shut down the computer?`}
      icon={<Power size={16} strokeWidth={1.5} />}
      iconTone="warn"
      widthClass="max-w-md"
      footer={
        <>
          <button type="button" className="btn-secondary" onClick={cancel} disabled={busy}>
            <X size={13} strokeWidth={1.5} /> Keep running
          </button>
          <button type="button" className="btn-primary" onClick={confirm} disabled={busy || remaining <= 0}>
            <Power size={13} strokeWidth={1.5} /> {busy ? "Scheduling…" : "Shut down"}
          </button>
        </>
      }
    >
      <p className="text-[12.5px] leading-relaxed text-ink-mid">
        FastManager will ask the operating system to power off in <span className="font-mono text-ink-hi">60 seconds</span>.
        You can abort with <span className="kbd">shutdown /a</span> on Windows or <span className="kbd">shutdown -c</span> on Linux.
      </p>
      <div className="mt-4 flex items-center justify-between rounded-[3px] border border-warn/30 bg-warn/[0.08] px-4 py-3">
        <span className="text-[11px] text-ink-mid">Confirmation window closes in</span>
        <span className="font-mono text-[20px] font-bold text-warn tabular-nums">{remaining}s</span>
      </div>
    </Modal>
  );
}
