import { mount } from "svelte";
import "./styles/tokens.css";
import "./styles/fonts.css";
import "./styles/base.css";
import App from "./App.svelte";
import { theme } from "./lib/state/theme.svelte";

theme.init();

const app = mount(App, { target: document.getElementById("app")! });

export default app;
