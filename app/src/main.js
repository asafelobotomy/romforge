import { mount } from "svelte";
import App from "./App.svelte";
// After App, so the shared rules come after the components' own, as they
// did when they lived in App's stylesheet.
import "./app.css";
// uQ's theme, when romforge runs on uQ (uq.svelte.js); its fallbacks are
// romforge's own colours.
import "./vendor/uq-tokens/uq-tokens.css";
import "./vendor/uq-tokens/uq-scrollbar.css";
import { followUq } from "./uq.svelte.js";
import { keepFocusInDialogs } from "./modalfocus.js";
import { arrowsTurnTabs } from "./tabkeys.js";

followUq();
keepFocusInDialogs();
arrowsTurnTabs();

export default mount(App, { target: document.getElementById("app") });
