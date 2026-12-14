import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import {LinkedPanelWindow} from "./workspace/LinkedPanelWindow";
const query=new URLSearchParams(location.search);const host=query.get("linkedPanel"),session=query.get("editorSession");
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {host&&session?<LinkedPanelWindow host={host} session={session}/>:<App />}
  </React.StrictMode>,
);
