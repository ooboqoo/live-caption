import React from "react";
import ReactDOM from "react-dom/client";
import { CaptionWindow } from "./app/CaptionWindow";
import "./styles/app.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <CaptionWindow />
  </React.StrictMode>
);
