// Entry. The bridge is imported FIRST: it registers the host's handlers
// before React renders, so no replayed event is missed.
import "./scene/bridge";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./theme/tokens.css";
import "./theme/base.css";

const root = document.getElementById("root");
if (root) createRoot(root).render(<App />);
