import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { MeetingPromptWindow } from "./components/MeetingPromptWindow";
import "./styles/index.css";

const windowParam = new URLSearchParams(window.location.search).get("window");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {windowParam === "meeting-prompt" ? <MeetingPromptWindow /> : <App />}
  </React.StrictMode>
);
