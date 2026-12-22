import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { aplicarPaletaGuardada } from "./primer-tema";
import "./styles.css";

// 0.8.1: primera pintura ya con el tema activo, sin destello
// del color por defecto (ver primer-tema.ts).
aplicarPaletaGuardada();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
