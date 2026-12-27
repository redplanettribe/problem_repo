"use client";

import { useEffect, useRef } from "react";
import {
  clearDraft,
  type Draft,
  type FormDraftSettings,
  markSent,
  readDraft,
  saveDraft,
} from "@/lib/form-draft";

/**
 * Keeps what is typed in the form around it as a draft, and puts it back when the form opens with
 * `restore`. It renders nothing to see: the form is the server's and the browser posts it, so without
 * JavaScript it works the same and keeps no draft. A press of the form's link to `cancelHref`, its
 * "Cancelar", clears the draft.
 *
 * `addressFields` are the fields the page reads from its address to choose what the form shows, for a
 * form that sends itself as a GET. That page fills fields in, so what it answers a GET with is kept
 * over the draft; and a form opened anew, with none of them in its address, is opened again with
 * the draft's, since the fields to fill in may not be there otherwise. None of them is a text the
 * Member wrote for the post.
 */
export function FormDraft({
  draftKey,
  restore,
  cancelHref,
  addressFields = [],
}: FormDraftSettings & {
  cancelHref: string;
  addressFields?: readonly string[];
}) {
  const marker = useRef<HTMLSpanElement>(null);
  // The names as text, since the server hands over a new array on each render.
  const addressNames = addressFields.join(" ");

  useEffect(() => {
    const form = marker.current?.closest("form");
    if (!form) return;
    const draft = restore ? readDraft(draftKey) : null;
    if (draft !== null) {
      const names = addressNames.split(" ").filter((name) => name !== "");
      const fuller = addressWithTheDrafts(names, draft);
      if (fuller !== null) {
        // Not the answer to a search: the draft holds what this address leaves out.
        saveDraft(draftKey, { ...draft, searchedFrom: null });
        window.location.replace(fuller);
        return;
      }
      if (!answersTheSearch(names, draft)) fillIn(form, draft);
      saveDraft(draftKey, draftOf(form));
    }
    return keepDraftOf(form, draftKey, cancelHref);
  }, [draftKey, restore, cancelHref, addressNames]);

  return <span ref={marker} hidden />;
}

// Saves the draft on each change and when the form is sent, and clears it on "Cancelar", until the
// function it returns is called.
function keepDraftOf(
  form: HTMLFormElement,
  draftKey: string,
  cancelHref: string,
): () => void {
  const save = () => saveDraft(draftKey, draftOf(form));
  const send = (event: SubmitEvent) => {
    const method = event.submitter?.getAttribute("formmethod") ?? form.method;
    if (method === "get") {
      const searchedFrom = window.location.search;
      saveDraft(draftKey, { ...draftOf(form), searchedFrom });
    } else {
      save();
      markSent(draftKey);
    }
  };
  const cancel = (event: MouseEvent) => {
    // Opened in another tab, the link leaves the form open here.
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    const link = (event.target as Element).closest("a");
    if (link?.getAttribute("href") === cancelHref) clearDraft(draftKey);
  };
  form.addEventListener("input", save);
  form.addEventListener("submit", send);
  form.addEventListener("click", cancel);
  return () => {
    form.removeEventListener("input", save);
    form.removeEventListener("submit", send);
    form.removeEventListener("click", cancel);
  };
}

function isInTheAddress(names: string[]): boolean {
  const address = new URLSearchParams(window.location.search);
  return names.some((name) => address.has(name));
}

// Whether this page is what the draft's search was answered with. One that failed leads Back to the
// page it was sent from, whose address holds an older text than the draft.
function answersTheSearch(names: string[], { searchedFrom }: Draft): boolean {
  return (
    searchedFrom !== null &&
    searchedFrom !== window.location.search &&
    isInTheAddress(names)
  );
}

// This page's address with the draft's `names` added, or null when it has some already, or a refusal
// to show, or the draft has none.
function addressWithTheDrafts(names: string[], draft: Draft): string | null {
  const address = new URLSearchParams(window.location.search);
  if (isInTheAddress(names) || address.has("error")) return null;
  const missing = draft.fields.filter(
    ([name, value]) => names.includes(name) && value !== "",
  );
  if (missing.length === 0) return null;
  missing.forEach(([name, value]) => address.append(name, value));
  return `${window.location.pathname}?${address}`;
}

function draftOf(form: HTMLFormElement): Draft {
  const fields = [...new FormData(form)].flatMap(
    ([name, value]): Draft["fields"] =>
      typeof value === "string" ? [[name, value]] : [],
  );
  return { fields, searchedFrom: null };
}

// A box or a choice the draft lacks was not ticked; a text it lacks was not in the form then, and
// is left as it is.
function fillIn(form: HTMLFormElement, { fields }: Draft) {
  for (const field of form.elements) {
    if (field instanceof HTMLTextAreaElement) {
      field.value = textIn(fields, field.name) ?? field.value;
    }
    if (!(field instanceof HTMLInputElement)) continue;
    if (field.type === "checkbox" || field.type === "radio") {
      field.checked = fields.some(
        ([name, value]) => name === field.name && value === field.value,
      );
    } else if (field.type !== "hidden" || "typed" in field.dataset) {
      field.value = textIn(fields, field.name) ?? field.value;
    }
  }
}

function textIn(fields: Draft["fields"], name: string): string | undefined {
  return fields.find(([field]) => field === name)?.[1];
}
