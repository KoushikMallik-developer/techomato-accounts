import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// Last-resort error display, outside React: if the UI itself crashes, show what happened
// and a way back instead of a blank window. Company data is unaffected (it lives in Rust).
function showFatal(message: string) {
  if (document.getElementById("fatal")) return;
  const box = document.createElement("div");
  box.id = "fatal";
  box.className = "fatal";
  const title = document.createElement("b");
  title.textContent = "Techomato Accounts hit an unexpected error. Your saved data is safe.";
  const pre = document.createElement("pre");
  pre.textContent = message;
  const btn = document.createElement("button");
  btn.textContent = "Reload the application";
  btn.onclick = () => location.reload();
  box.append(title, pre, btn);
  document.body.append(box);
  btn.focus();
}
window.addEventListener("error", (e) => showFatal(String(e.error?.stack ?? e.message)));
window.addEventListener("unhandledrejection", (e) => {
  // Command errors are handled where they are awaited; anything else is a bug worth showing.
  const r = e.reason;
  if (r instanceof Error) showFatal(String(r.stack ?? r.message));
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
