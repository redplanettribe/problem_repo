import type { components, paths } from "../api-types";
import { api } from "./client";

export type Problem = components["schemas"]["Problem"];
/** A Category: the slug that names it in an address and the form, and its Spanish name. */
export type Category = components["schemas"]["Category"];
/** A Problem as every list shows it: its excerpt, not its whole description. */
export type ProblemSummary = components["schemas"]["ProblemSummary"];
/** A Problem as the list and the search results show it: a summary and its Categories. */
export type ProblemListItem = components["schemas"]["ProblemListItem"];
/** One page of the list: its Problems, the page's number, how many a page holds, how many in all,
 * and the Category and the Tag that narrowed it, if any. */
export type ProblemListPage = components["schemas"]["ProblemList"];
/** The Member a Problem is posted by: the Username as typed, and folded for a Public page's address. */
export type PostedBy = components["schemas"]["PostedBy"];
/** What a Member's Public page shows: their Username, their Avatar, one page of the Problems they
 * posted and how many Solutions they did. */
export type PublicPage = components["schemas"]["PublicPage"];
/** What the sitemap lists from the Problems: each visible one, by its address's parts and when it
 * last changed, and the slug of each Category that holds one. */
export type ProblemSitemap = components["schemas"]["ProblemSitemap"];
/** What a search found: one page of Problems, the words as the API cleaned them, and whether
 * the Problems are similar ones rather than matches. */
export type ProblemSearchResults =
  components["schemas"]["ProblemSearchResults"];
/** Whether the Member asking may post a Problem now, and if not, why and for how long. */
export type PostingState = components["schemas"]["PostingState"];
/** A wait rounded up, in minutes under an hour and in hours otherwise. */
export type Wait = components["schemas"]["Wait"];

/** The outcome codes the API sends the browser back to /publicar with, as `error`. */
export type PostingPageError = components["schemas"]["PostingPageError"];
/** Those it sends the browser back to a Problem's edit page with, as `error`. */
export type ProblemEditPageError =
  components["schemas"]["ProblemEditPageError"];
/** The groups of codes the two nest, which other pages can receive too. */
export type ProblemTextCode = components["schemas"]["ProblemTextCode"];
export type ProblemFormCode = components["schemas"]["ProblemFormCode"];
export type CategoriesCode = components["schemas"]["CategoriesCode"];
export type TagsCode = components["schemas"]["TagsCode"];
export type PostingCapCode = components["schemas"]["PostingCapCode"];

/** The outcome codes the API sends the browser to a Problem's page with, as `error` and `aviso`. */
export type ProblemPageError = components["schemas"]["ProblemPageError"];
export type ProblemPageNotice = components["schemas"]["ProblemPageNotice"];
/** The code of what its poster sent for a Hidden post, which the page of either kind can receive. */
export type HiddenPostCode = components["schemas"]["HiddenPostCode"];

/** The outcome codes the API sends the browser to the home page with, as `error` and `aviso`. */
export type HomePageError = components["schemas"]["HomePageError"];
export type HomePageNotice = components["schemas"]["HomePageNotice"];
/** Those it sends the browser back to the list of either kind of post with, as `error`. */
export type PostListPageError = components["schemas"]["PostListPageError"];

// Where the form at /publicar posts. The browser itself makes that request, to a path of the
// site which Next forwards to the API (ADR 0003), so it is not a call made from here; typing it
// as a path of the contract makes a renamed route a type error.
export const POST_PROBLEM_PATH = "/api/v1/problems" satisfies keyof paths;

/**
 * The address of a Problem's page (ADR 0018): its number and the slug of its current title, or
 * the bare number when the slug is empty. Every link to a Problem and its canonical address
 * are built here, so no two of them can disagree.
 */
export function problemPath({
  number,
  slug,
}: {
  number: number;
  slug: string;
}): string {
  return slug ? `/problemas/${number}-${slug}` : `/problemas/${number}`;
}

// Where the edit form posts, which the browser itself requests as it does the posting form.
const EDIT_PROBLEM_PATH =
  "/api/v1/problems/{number}/edit" satisfies keyof paths;

/** Where the edit form of the Problem with the public `number` posts. */
export function saveEditPath(number: number): string {
  return EDIT_PROBLEM_PATH.replace("{number}", String(number));
}

/**
 * The address of a Problem's edit page, which hangs from the address of its page; the API
 * sends a refused edit back to the same address, built from the title as stored.
 */
export function editFormPath(problem: { number: number; slug: string }) {
  return `${problemPath(problem)}/editar`;
}

// Where the confirmation page's "Sí, eliminar" posts, which the browser itself requests as it
// does the edit form.
const REMOVE_PROBLEM_PATH =
  "/api/v1/problems/{number}/remove" satisfies keyof paths;

/** Where the confirmation of removing the Problem with the public `number` posts. */
export function confirmRemovalPath(number: number): string {
  return REMOVE_PROBLEM_PATH.replace("{number}", String(number));
}

/**
 * The address of the page where a Problem's poster confirms removing it, which hangs from the
 * address of its page as the edit page does.
 */
export function removalFormPath(problem: { number: number; slug: string }) {
  return `${problemPath(problem)}/eliminar`;
}

/**
 * The login page, told to come back to the Problem with the public `number` once logged in: a
 * destination the API keeps, and the one it sends a logged-out Vote, edit or removal to.
 */
export function logInToProblemPath(number: number): string {
  return `/entrar?destino=problema-${number}`;
}

/**
 * The address of a Member's Public page (ADR 0021): their folded Username, which the API
 * answers beside the Username as typed, so no page folds one itself. Page 1 is the bare
 * address; any later one adds `?pagina=N`.
 */
export function publicPagePath(usernameFolded: string, page = 1): string {
  const path = `/miembros/${encodeURIComponent(usernameFolded)}`;
  return page === 1 ? path : `${path}?pagina=${page}`;
}

/** The orders of the list: newest first, or by Votes, most first, ties newest first. */
export type ListOrder = NonNullable<
  NonNullable<paths["/api/v1/problems"]["get"]["parameters"]["query"]>["order"]
>;

/** What narrows the list: the slug of a Category, a Tag in any spelling, or both. */
export type ListNarrowing = { category?: string; tag?: string };

/**
 * Page `page` of the Problems in `order`, 20 to a page, each with its count of Votes and whether
 * the Member whose request is being rendered holds one, the API knowing who asks from the
 * cookies the client forwards; with `narrowing`, only those filed under its Category and
 * carrying its Tag, and the answer names both as the API reads them.
 *
 * Null when the API answers 404: a Category it does not hold, or a Tag no visible Problem
 * carries. Any other failure throws, so the error page renders, because an empty list would
 * claim there are no Problems.
 */
export async function listProblems(
  order: ListOrder,
  page: number,
  narrowing: ListNarrowing = {},
): Promise<ProblemListPage | null> {
  const { data, response } = await api.GET("/api/v1/problems", {
    params: { query: { order, page, ...narrowing } },
    cache: "no-store",
  });
  if (response.status === 404) return null;
  if (!data) {
    throw new Error(`Listing Problems answered ${response.status}`);
  }
  return data;
}

/**
 * The Problem with the public `number`, or null when the person whose request is being rendered
 * may see no Problem with it. A Hidden one is read only by the Member it was posted by, the
 * API knowing who asks from the cookies the client forwards, and comes marked `hidden`.
 *
 * Only the API's 404 is null; any other failure throws, so the error page renders rather than
 * a 404 that would claim the Problem does not exist.
 */
export async function readProblem(number: number): Promise<Problem | null> {
  const { data, response } = await api.GET("/api/v1/problems/{number}", {
    params: { path: { number } },
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(`Reading Problem ${number} answered ${response.status}`);
}

/**
 * Page `page` of the Public page of the Member whose Username is `username` in any spelling,
 * 20 Problems to a page, newest first, or null when no Member has that Username: nobody picked
 * it, the Member left the site, or the text could not be one. The API knows who asks from the
 * cookies the client forwards, and lists and counts their Hidden Problems only to themselves.
 *
 * Only the API's 404 is null; any other failure throws, so the error page renders rather than
 * a 404 that would claim the Member does not exist.
 */
export async function readPublicPage(
  username: string,
  page: number,
): Promise<PublicPage | null> {
  const { data, response } = await api.GET(
    "/api/v1/members/{username}/problems",
    {
      params: { path: { username }, query: { page } },
      cache: "no-store",
    },
  );
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(`Reading a Public page answered ${response.status}`);
}

/**
 * Page `page` of the Problems that hold every word of `words`, best match first, 20 to a page,
 * or the similar Problems when none matches exactly. The API cleans the words and answers them
 * as `query`, and knows who asks from the cookies the client forwards only to fill `votedByMe`.
 * The words travel in the query string, which neither the site's log nor the API's records.
 *
 * Any failure throws, a search that ran out of time included, so the error page renders rather
 * than a page claiming nothing was found.
 */
export async function searchProblems(
  words: string,
  page: number,
): Promise<ProblemSearchResults> {
  const { data, response } = await api.GET("/api/v1/problems/search", {
    params: { query: { q: words, page } },
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Searching Problems answered ${response.status}`);
  }
  return data;
}

/**
 * How many Problems the Member who is logged in posted that are still on the site, their
 * Hidden ones included, as `/perfil` and the leave confirmation count them. It is the total of
 * their own Public page, read as them, so the three numbers cannot disagree (spec #249);
 * `usernameFolded` is theirs, from `/api/v1/me`. One item is asked for, as only the total is
 * read.
 *
 * Any failure throws, as does an answer that is not the Member's own page, so the error page
 * renders rather than a count that leaves out their Hidden Problems.
 */
export async function countOwnProblems(
  usernameFolded: string,
): Promise<number> {
  const { data, response } = await api.GET(
    "/api/v1/members/{username}/problems",
    {
      params: { path: { username: usernameFolded }, query: { perPage: 1 } },
      cache: "no-store",
    },
  );
  if (!data) {
    throw new Error(
      `Reading the Member's own Public page answered ${response.status}`,
    );
  }
  if (!data.isMe) {
    throw new Error("The Member's own Public page was not read as theirs");
  }
  return data.problems.total;
}

/**
 * What the sitemap lists from the Problems: every visible one, in order of number, and the slug
 * of each Category at least one of them is filed under, in the list's order.
 *
 * Any failure throws, so the sitemap fails rather than tell search engines that the Problems it
 * left out are gone.
 */
export async function readProblemSitemap(): Promise<ProblemSitemap> {
  const { data, response } = await api.GET("/api/v1/problems/sitemap", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(
      `Listing the sitemap's Problems answered ${response.status}`,
    );
  }
  return data;
}

/**
 * Whether the Member whose request is being rendered may post a Problem now: the API answers
 * for the Member the forwarded cookies name, from the same checks a post runs, so the form says
 * so before they write.
 *
 * Any failure throws, so the error page renders rather than a form the post would refuse, or no
 * form when one would be taken.
 */
export async function readPostingState(): Promise<PostingState> {
  const { data, response } = await api.GET("/api/v1/problems/posting", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Reading the posting state answered ${response.status}`);
  }
  return data;
}

/**
 * Every Category a Problem may be filed under, in the list's order, "Otro" last: the boxes of
 * the posting form and the edit form.
 *
 * Any failure throws, so the error page renders rather than a form with no box to tick, which
 * the API would refuse.
 */
export async function listCategories(): Promise<Category[]> {
  const { data, response } = await api.GET("/api/v1/problems/categories", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Listing the Categories answered ${response.status}`);
  }
  return data;
}

/**
 * The display forms of the Tags the most visible Problems carry, most used first, at most 20,
 * which the forms hint under their Tags field; empty when no visible Problem carries one.
 *
 * Any failure throws, as every read of the forms' page does, so the error page renders.
 */
export async function listPopularTags(): Promise<string[]> {
  const { data, response } = await api.GET("/api/v1/problems/tags/popular", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Listing the popular Tags answered ${response.status}`);
  }
  return data;
}
