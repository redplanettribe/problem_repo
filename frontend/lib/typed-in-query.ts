// What a refusal carries back to a form in the query string of its page, under the names of the form's
// fields, as `typed_in_query.rs` of the API writes it.

export type Query = Record<string, string | string[] | undefined>;

/** The one value of the field `name` in the query; a field missing or repeated is empty. */
export function fieldIn(query: Query, name: string): string {
  const value = query[name];
  return typeof value === "string" ? value : "";
}

/** Whether a refusal left out of the address a text too long for it. */
export function isTextMissing(query: Query): boolean {
  return query.incompleto !== undefined;
}
