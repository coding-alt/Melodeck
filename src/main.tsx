import "@fontsource-variable/noto-sans-sc";
import "@fontsource-variable/outfit";
import "./styles/tokens.css";
import "./styles/app.css";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
