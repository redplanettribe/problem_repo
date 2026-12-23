"use client";

import { useEffect, useRef } from "react";
import {
  clearDraft,
  type Draft,
  type FormDraftSettings,
  markNotStored,
  markPosted,
  readDraft,
  saveDraft,
} from "@/lib/form-draft";

/**
 * Keeps what is typed in the form around it as a draft, and puts it back when the form opens with
 * `restore`. It renders nothing to see: the form is the server's and the browser posts it, so without
 * JavaScript it works the same and keeps no draft.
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
  addressFields = [],
}: FormDraftSettings & { addressFields?: readonly string[] }) {
  const marker = useRef<HTMLSpanElement>(null);
  // The names as text, since the server hands over a new array on each render.
  const addressNames = addressFields.join(" ");

  useEffect(() => {
    const form = marker.current?.closest("form");
    if (!form) return;
    markNotStored(draftKey);

    const draft = restore ? readDraft(draftKey) : null;
    if (draft !== null) {
      const names = addressNames.split(" ").filter((name) => name !== "");
      const address = new URLSearchParams(window.location.search);
      const inAddress = names.some((name) => address.has(name));
      if (!inAddress && !address.has("error")) {
        const missing = draft.fields.filter(
          ([name, value]) => names.includes(name) && value !== "",
        );
        if (missing.length > 0) {
          missing.forEach(([name, value]) => address.append(name, value));
          // No longer as sent by a search: the draft holds what this address leaves out.
          saveDraft(draftKey, { ...draft, searching: false });
          window.location.replace(`${window.location.pathname}?${address}`);
          return;
        }
      }
      if (!(draft.searching && inAddress)) fillIn(form, draft);
      saveDraft(draftKey, draftOf(form));
    }

    const save = () => saveDraft(draftKey, draftOf(form));
    const send = (event: SubmitEvent) => {
      const method = event.submitter?.getAttribute("formmethod") ?? form.method;
      const searching = method === "get";
      saveDraft(draftKey, { ...draftOf(form), searching });
      if (!searching) markPosted(draftKey);
    };
    const cancel = (event: MouseEvent) => {
      // Opened in another tab, the link leaves the form open here.
      if (event.ctrlKey || event.metaKey || event.shiftKey) return;
      const pressed = event.target as Element;
      if (pressed.closest("[data-cancels-draft]")) clearDraft(draftKey);
    };
    form.addEventListener("input", save);
    form.addEventListener("submit", send);
    form.addEventListener("click", cancel);
    return () => {
      form.removeEventListener("input", save);
      form.removeEventListener("submit", send);
      form.removeEventListener("click", cancel);
    };
  }, [draftKey, restore, addressNames]);

  return <span ref={marker} hidden />;
}

function draftOf(form: HTMLFormElement): Draft {
  const fields = [...new FormData(form)].flatMap(
    ([name, value]): Draft["fields"] =>
      typeof value === "string" ? [[name, value]] : [],
  );
  return { fields, searching: false };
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
