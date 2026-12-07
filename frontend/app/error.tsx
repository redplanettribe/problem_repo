"use client";

import { ServerErrorPage } from "./server-error-page";

// Any error while rendering a page renders the Spanish 500 page inside the root layout.
export default function ErrorPage() {
  return <ServerErrorPage />;
}
