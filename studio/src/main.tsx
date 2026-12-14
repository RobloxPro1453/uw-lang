import React from "react";
import ReactDOM from "react-dom/client";
import "dockview/dist/styles/dockview.css";
import "@xyflow/react/dist/style.css";
import "./index.css";
import App from "./App";
import { StoreProvider } from "./store";

const rootEl = document.getElementById("root");
if (!rootEl) throw new Error("UW Studio: #root kökü bulunamadı (index.html kontrol edin).");

ReactDOM.createRoot(rootEl).render(
  <React.StrictMode>
    <StoreProvider>
      <App />
    </StoreProvider>
  </React.StrictMode>,
);
