import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import "./zoom";

window.addEventListener("contextmenu", (e) => {
  const el = e.target as HTMLElement | null;
  if (!el) return;
  if (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable) return;
  e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
