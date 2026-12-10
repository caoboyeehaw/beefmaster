import { render } from "solid-js/web";
import "./styles.css";
import { App } from "./App";
import { installSounds } from "./lib/sound";

installSounds();

render(() => <App />, document.getElementById("root")!);
