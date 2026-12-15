import React from "react";
import ReactDOM from "react-dom/client";
import {flushSync} from "react-dom";
import App from "./App";
import {LinkedPanelWindow} from "./workspace/LinkedPanelWindow";
const query=new URLSearchParams(location.search);const host=query.get("linkedPanel"),session=query.get("editorSession");
import "./styles.css";
import {installDialogExitMotion} from "./workspace/dialogExitMotion";
installDialogExitMotion();

const root=ReactDOM.createRoot(document.getElementById("root")!);
const view=<React.StrictMode>{host&&session?<LinkedPanelWindow host={host} session={session}/>:<App />}</React.StrictMode>;
// A reloaded linked document must install its transport before document readiness,
// not wait for React's deferred first commit behind owner rendering/visual tasks.
// This is only the initial child mount; subsequent snapshots remain concurrent.
if(host&&session)flushSync(()=>root.render(view));else root.render(view);
