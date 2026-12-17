// A number as the site writes it: digits only, no sign, no leading zero.
const NUMBER = /^[1-9][0-9]*$/;

/**
 * The number of the Problem or the Solution an address segment names, everything before its first
 * hyphen (ADR 0018), or null when that is no number either could have.
 */
export function postNumberIn(segment: string): number | null {
  const hyphen = segment.indexOf("-");
  const digits = hyphen === -1 ? segment : segment.slice(0, hyphen);
  const number = Number(digits);
  // Past the largest safe integer a number would be read as a different one.
  return NUMBER.test(digits) && Number.isSafeInteger(number) ? number : null;
}
