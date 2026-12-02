import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/onest";
import "@fontsource-variable/martian-mono";
import "./App.css";
import App from "./App";
import Popup from "./Popup";

// The privacy-mode notification window loads the same bundle at #popup.
const isPopup = location.hash === "#popup";
if (isPopup) document.documentElement.classList.add("popup-root");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isPopup ? <Popup /> : <App />}</React.StrictMode>,
);
