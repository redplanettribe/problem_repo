/** Whether a value the query string carries is one of the codes `codes` has an entry for. */
export function isKeyOf<T extends object>(
  codes: T,
  value: unknown,
): value is keyof T {
  return typeof value === "string" && Object.hasOwn(codes, value);
}
