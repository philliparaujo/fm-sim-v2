import { mount } from "svelte";
import App from "./App.svelte";
import Viewer from "./Viewer.svelte";
import "@fontsource/barlow-condensed/latin-500.css";
import "@fontsource/barlow-condensed/latin-600.css";
import "@fontsource/barlow-condensed/latin-700.css";
import "@fontsource/barlow-semi-condensed/latin-400.css";
import "@fontsource/barlow-semi-condensed/latin-600.css";
import "@fontsource/barlow-semi-condensed/latin-700.css";
import "./app.css";

const target = document.getElementById("app");
if (!target) throw new Error("missing #app element");

// `?viewer=1` opens the debug viewer (an exhibition game with every overlay).
const viewer = new URLSearchParams(window.location.search).get("viewer") === "1";

export default mount(viewer ? Viewer : App, { target });
