import type { Wait } from "./api/problems";
import { postNumberIn } from "./post-number";

type Query = Record<string, string | string[] | undefined>;

// What travels beside an outcome code, by the names the API writes. None is in the contract (ADR
// 0028), and anyone can edit an address, so each reader checks or bounds what it takes.
const MINUTES = "minutos";
const HOURS = "horas";
const POSTED_BEFORE = "numero";
const TAG = "etiqueta";
const USERNAME = "nombre";
/** The site writes this one too, when the second step of proposing leads back to the first. */
export const ADDRESSING_SOLUTION = "solucion";
const ADDRESSED_PROBLEM = "problema";
const ANSWERED_COMMENT = "responder";
const EARLIER_COMMENT = "comentario";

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

// The number of a post or of a Comment, or null when the address names none.
function numberIn(value: string | string[] | undefined): number | null {
  // A number alone, not the segment of an address, which may go on after a hyphen.
  return typeof value === "string" && !value.includes("-")
    ? postNumberIn(value)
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

/** The number of the Problem that the Solution it was picked for already addresses. */
export function addressedProblemIn(query: Query): number | null {
  return numberIn(query[ADDRESSED_PROBLEM]);
}

/** The number of the Comment, a Reply or not, whose form a refused Reply was sent from. */
export function answeredCommentIn(query: Query): number | null {
  return numberIn(query[ANSWERED_COMMENT]);
}

/** The number of the Comment the Member had written already with the same text, in the same place. */
export function earlierCommentIn(query: Query): number | null {
  return numberIn(query[EARLIER_COMMENT]);
}

// How much of the Tag a refusal names a page shows: the API cuts it to 40 characters already, and
// an address written by hand gets no more.
const NAMED_TAG_CHARACTERS = 40;

/** The Tag a refusal names, the first should the address repeat it; empty when it names none. */
export function refusedTagIn(query: Query): string {
  const tag = [query[TAG] ?? ""].flat()[0] ?? "";
  return firstCharacters(tag, NAMED_TAG_CHARACTERS);
}

// As many as the API sends back.
const REFUSED_USERNAME_CHARACTERS = 40;

/** What was typed as the Username a refusal is about, or undefined when the address has none. */
export function refusedUsernameIn(query: Query): string | undefined {
  const typed = query[USERNAME];
  return typeof typed === "string"
    ? firstCharacters(typed, REFUSED_USERNAME_CHARACTERS)
    : undefined;
}

function firstCharacters(text: string, count: number): string {
  return Array.from(text).slice(0, count).join("");
}
