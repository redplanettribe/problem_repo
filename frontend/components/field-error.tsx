import type { ReactNode } from "react";

/** The sentence that says why a field was refused, or nothing when it was not. */
export function FieldError({ id, error }: { id: string; error?: ReactNode }) {
  return error === undefined ? null : (
    <p id={id} className="form-error" role="alert">
      {error}
    </p>
  );
}

/** The ids of the lines that describe a field, those it has. */
export function describedBy(...ids: (string | false | undefined)[]): string {
  return ids.filter(Boolean).join(" ");
}
