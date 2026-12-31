import type { components, paths } from "../api-types";
import type { ThreadOrder } from "./comments";

/** Why the API refused a press of a Post's pill, a group of codes that every page with one receives. */
export type VoteCode = components["schemas"]["VoteCode"];

/** The kinds of post a Vote is on. */
export type VotedPost = "Problem" | "Solution";
/** Everything a Vote is on: a Post of either kind, or a Comment, a Reply or not. */
export type VotedKind = VotedPost | "Comment";

// Where the pill posts to cast a Vote and to withdraw one, for each kind. The browser
// itself makes those requests, to a path of the site which Next forwards to the API (ADR 0003), so
// they are not calls made from here; typing them as paths of the contract makes a renamed route a
// type error.
const VOTE_PATHS = {
  Problem: {
    cast: "/api/v1/problems/{number}/vote",
    withdraw: "/api/v1/problems/{number}/vote/withdraw",
  },
  Solution: {
    cast: "/api/v1/solutions/{number}/vote",
    withdraw: "/api/v1/solutions/{number}/vote/withdraw",
  },
  Comment: {
    cast: "/api/v1/comments/{number}/vote",
    withdraw: "/api/v1/comments/{number}/vote/withdraw",
  },
} as const satisfies Record<
  VotedKind,
  Record<"cast" | "withdraw", keyof paths>
>;

/** Where the pill of the `kind` with the public `number` posts to do `action`. */
export function votePath(
  kind: VotedKind,
  action: "cast" | "withdraw",
  number: number,
): string {
  return VOTE_PATHS[kind][action].replace("{number}", String(number));
}

/**
 * Where the pill was pressed, as its form's fields name it to the API, which sends the browser
 * back there: in `desde` the list newest first or the list by Votes, and beside it what narrows
 * that list and its page; or the home page, `inicio`. A post's own page sends none.
 */
export type VotedFrom = Omit<components["schemas"]["VoteForm"], "desde"> & {
  desde: "lista" | "mas-votados" | "inicio";
};

/**
 * What the pill of a Comment sends instead: the order the thread was being read in, as the API named
 * it, since the page the Comment is on is worked out again in that order.
 */
export type VotedFromThread = Required<
  components["schemas"]["CommentVoteForm"]
> & { orden: ThreadOrder };
