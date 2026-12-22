import type { Wait } from "./api/problems";
import { postNumberIn } from "./post-number";

type Query = Record<string, string | string[] | undefined>;

// What travels beside an outcome code, by the names the API writes. None is in the contract (ADR
// 0028), and anyone can edit an address, so each reader checks or bounds what it takes.
const MINUTES = "minutos";
const HOURS = "horas";
const POSTED_BEFORE = "numero";
const TAG = "etiqueta";
/** The site writes this one too, when the second step of proposing leads back to the first. */
export const ADDRESSING_SOLUTION = "solucion";

// No wait is longer than a day, which the login page says in minutes: four digits.
const COUNT = /^[1-9][0-9]{0,3}$/;

function countIn(value: string | string[] | undefined): number | null {
  return typeof value === "string" && COUNT.test(value) ? Number(value) : null;
}

/** The wait until what a limit refused fits, or null when the address names none. */
export function waitIn(query: Query): Wait | null {
  const minutes = countIn(query[MINUTES]);
  if (minutes !== null) return { minutes };
  const hours = countIn(query[HOURS]);
  return hours === null ? null : { hours };
}

// The number of a post, or null when the address names none.
function numberIn(number: string | string[] | undefined): number | null {
  // A number alone, not the segment of an address, which may go on after a hyphen.
  return typeof number === "string" && !number.includes("-")
    ? postNumberIn(number)
    : null;
}

/** The number of the Problem the Member had posted already, which a duplicate names. */
export function postedBeforeIn(query: Query): number | null {
  return numberIn(query[POSTED_BEFORE]);
}

/** The number of the Solution that already addresses the Problem it was proposed for. */
export function addressingSolutionIn(query: Query): number | null {
  return numberIn(query[ADDRESSING_SOLUTION]);
}

// How much of the Tag a refusal names a page shows: the API cuts it to 40 characters already, and
// an address written by hand gets no more.
const NAMED_TAG_CHARACTERS = 40;

/** The Tag a refusal names, the first should the address repeat it; empty when it names none. */
export function refusedTagIn(query: Query): string {
  const tag = [query[TAG] ?? ""].flat()[0] ?? "";
  return Array.from(tag).slice(0, NAMED_TAG_CHARACTERS).join("");
}
