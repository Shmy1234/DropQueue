import { Customer } from "./Customer";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles.css";

const drop = new URLSearchParams(location.search).get("drop");
const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      {drop === null ? <App /> : <Customer id={drop} />}
    </StrictMode>,
  );
}
