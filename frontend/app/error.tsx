"use client";

import { useRequestId } from "./_components/request-id";
import { ServerErrorPage } from "./_components/server-error-page";

// Any error while rendering a page renders the Spanish 500 page inside the root layout, with
// the request id of the failed render as its reference code. The digest stands in if the
// layout gave no id.
export default function ErrorPage({
  error,
}: {
  error: Error & { digest?: string };
}) {
  const requestId = useRequestId();
  return <ServerErrorPage reference={requestId ?? error.digest} />;
}
