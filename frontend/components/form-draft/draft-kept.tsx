"use client";

import { type ReactNode, useEffect, useSyncExternalStore } from "react";
import { hasDraft, markNotStored } from "@/lib/form-draft";

// Nothing announces a change: what a refused page says is settled when it opens.
const neverChanges = () => () => {};

/**
 * On a page that says a form was refused: `kept` when the tab holds its draft, and otherwise
 * `children`, which the server renders and stays without JavaScript or storage.
 */
export function DraftKept({
  draftKey,
  kept,
  children,
}: {
  draftKey: string;
  kept: ReactNode;
  children: ReactNode;
}) {
  const hasOne = useSyncExternalStore(
    neverChanges,
    () => hasDraft(draftKey),
    () => false,
  );
  // The form may not be on the page to note it, when a block or a cap is in its place.
  useEffect(() => markNotStored(draftKey), [draftKey]);
  return hasOne ? kept : children;
}
