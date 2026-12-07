"use client";

import { createContext, useContext, type ReactNode } from "react";

// Hands the request id of the server render to the Client Components below the root layout,
// so the 500 page can show it as its reference code.
const RequestIdContext = createContext<string | undefined>(undefined);

export function RequestIdProvider({
  requestId,
  children,
}: {
  requestId: string | undefined;
  children: ReactNode;
}) {
  return <RequestIdContext value={requestId}>{children}</RequestIdContext>;
}

export function useRequestId() {
  return useContext(RequestIdContext);
}
