// Confirmation / prompt dialogs: Y or Enter accepts, N or Esc declines.
import { useEffect, useState } from "react";
import { useKeys } from "../keyboard";

/** Return focus to wherever it was (e.g. the form field) when the dialog closes. */
function useRestoreFocus() {
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    return () => { setTimeout(() => prev?.isConnected && prev.focus(), 0); };
  }, []);
}

export function Confirm({ message, onDone }: { message: string; onDone(ok: boolean): void }) {
  useRestoreFocus();
  useKeys({ Y: () => onDone(true), Enter: () => onDone(true), N: () => onDone(false), Escape: () => onDone(false) }, true, true);
  return (
    <div className="overlay">
      <div className="modal" role="alertdialog" aria-label={message}>
        <div className="modal-msg">{message}</div>
        <div className="modal-actions">
          <button autoFocus onClick={() => onDone(true)}><u>Y</u>es</button>
          <button onClick={() => onDone(false)}><u>N</u>o</button>
        </div>
      </div>
    </div>
  );
}

export function Prompt({ message, initial, onDone }: { message: string; initial: string; onDone(v: string | null): void }) {
  const [v, setV] = useState(initial);
  useRestoreFocus();
  useKeys({ Enter: () => onDone(v), Escape: () => onDone(null) }, true, true);
  return (
    <div className="overlay">
      <div className="modal" role="dialog" aria-label={message}>
        <label className="modal-msg">{message}
          <input autoFocus value={v} onChange={(e) => setV(e.target.value)} />
        </label>
        <div className="modal-actions muted">Enter to accept · Esc to cancel</div>
      </div>
    </div>
  );
}
