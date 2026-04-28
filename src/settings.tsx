import React from "react";
import ReactDOM from "react-dom/client";
import { SettingsWindow } from "./app/SettingsWindow";
import "./styles/app.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <SettingsWindow />
  </React.StrictMode>
);
