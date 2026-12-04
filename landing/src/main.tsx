import React from "react";
import { createRoot, hydrateRoot } from "react-dom/client";
import "./styles/index.css";
import App from "./App";

const rootEl = document.getElementById("root")!;
const app = (
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

if (rootEl.hasChildNodes() && !rootEl.innerHTML.trim().startsWith("<!--")) {
  hydrateRoot(rootEl, app);
} else {
  createRoot(rootEl).render(app);
}
