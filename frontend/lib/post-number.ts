// A number as the site writes it: digits only, no sign, no leading zero.
const NUMBER = /^[1-9][0-9]*$/;

/** The public number `digits` writes, a Post's or a Comment's, or null when it writes none. */
export function publicNumberIn(digits: string): number | null {
  const number = Number(digits);
  // Past the largest safe integer a number would be read as a different one.
  return NUMBER.test(digits) && Number.isSafeInteger(number) ? number : null;
}

/**
 * The number of the Problem or the Solution an address segment names, everything before its first
 * hyphen (ADR 0018), or null when that is no number either could have.
 */
export function postNumberIn(segment: string): number | null {
  const hyphen = segment.indexOf("-");
  return publicNumberIn(hyphen === -1 ? segment : segment.slice(0, hyphen));
}
