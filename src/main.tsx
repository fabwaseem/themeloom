// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { QueryClientProvider } from "@tanstack/react-query";
import { createRoot } from "react-dom/client";
import { App } from "./features/shell/App";
import { Guard } from "./features/shell/Guard";
import { client } from "./lib/actions";
import "./styles/app.css";

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <QueryClientProvider client={client}>
      <Guard>
        <App />
      </Guard>
    </QueryClientProvider>,
  );
