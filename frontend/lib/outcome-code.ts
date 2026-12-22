import { isKeyOf } from "./is-key-of";

/**
 * Marks a code whose sentence the page takes from the API's current state instead: an old address
 * must not say a Member is Blocked, or at a limit, once they no longer are.
 */
export const SHOWN_FROM_STATE = Symbol("shown from the API's state");

/**
 * What a page shows for each outcome code of one of its sets: the key of its copy, or
 * SHOWN_FROM_STATE. Written `as const satisfies OutcomeCopy<Set>`, with the set's type from the
 * API contract, it fails the type check when a code is missing or is no longer in the set.
 */
export type OutcomeCopy<Code extends string> = Record<
  Code,
  string | typeof SHOWN_FROM_STATE
>;

/** What a page makes of the outcome code in its address. */
type ReadOutcome<Copy> = {
  /** The copy of the code; null when there is no code, or none with copy of its own. */
  copy: Exclude<Copy[keyof Copy], typeof SHOWN_FROM_STATE> | null;
  /** Whether the address carries a code the page does not know. */
  unknown: boolean;
};

/**
 * Reads `value`, the `error` or the `aviso` of a page's address, against the page's copy for that
 * set. A page shows <UnknownRefusal> for an unknown `error`, and nothing for an unknown `aviso`:
 * the site never claims that something was done.
 */
export function readOutcome<Copy extends OutcomeCopy<string>>(
  outcomes: Copy,
  value: string | string[] | undefined,
): ReadOutcome<Copy> {
  if (!isKeyOf(outcomes, value)) {
    return { copy: null, unknown: value !== undefined };
  }
  const copy = outcomes[value];
  // Asserted because the comparison does not narrow a generic Copy[keyof Copy].
  return {
    copy:
      copy === SHOWN_FROM_STATE
        ? null
        : (copy as Exclude<Copy[keyof Copy], typeof SHOWN_FROM_STATE>),
    unknown: false,
  };
}
