"use client";

import { useEffect, useRef } from "react";
import { clearEveryDraft, clearPostedDraft } from "@/lib/form-draft";

/** On the page that says a post or an edit was stored: clears its draft, that of a form `form` names. */
export function ClearPostedDraft({ form }: { form: string }) {
  useEffect(() => clearPostedDraft(form), [form]);
  return null;
}

/** In the form that logs the Member out or erases them: clears every draft once it is sent. */
export function ClearDraftsOnSubmit() {
  const marker = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const form = marker.current?.closest("form");
    form?.addEventListener("submit", clearEveryDraft);
    return () => form?.removeEventListener("submit", clearEveryDraft);
  }, []);
  return <span ref={marker} hidden />;
}
