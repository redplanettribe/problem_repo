import type { paths } from "../api-types";

// Where the pill posts to cast a Vote and to withdraw one. The browser itself makes those
// requests, to a path of the site which Next forwards to the API (ADR 0003), so they are not
// calls made from here; typing them as paths of the contract makes a renamed route a type error.
const CAST_VOTE_PATH = "/api/v1/problems/{number}/vote" satisfies keyof paths;
const WITHDRAW_VOTE_PATH =
  "/api/v1/problems/{number}/vote/withdraw" satisfies keyof paths;

/** Where the pill of the Problem with the public `number` posts to cast a Vote. */
export function castVotePath(number: number): string {
  return CAST_VOTE_PATH.replace("{number}", String(number));
}

/** Where the pill of the Problem with the public `number` posts to withdraw a Vote. */
export function withdrawVotePath(number: number): string {
  return WITHDRAW_VOTE_PATH.replace("{number}", String(number));
}

/**
 * Where the pill was pressed, as its form's `desde` names it to the API, which sends the browser
 * back there: the list newest first, or the list by Votes. The Problem's own page sends none.
 */
export type VotedFrom = "lista" | "mas-votados";
