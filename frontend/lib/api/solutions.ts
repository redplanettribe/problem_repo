import type { components, paths } from "../api-types";
import { ADDRESSING_SOLUTION } from "../outcome-parameters";
import { api } from "./client";
import {
  type Category,
  type ListNarrowing,
  type ListOrder,
  problemPath,
  publicPagePath,
} from "./problems";

/** A Solution as every list shows it: its excerpt, not its whole description. */
export type SolutionSummary = components["schemas"]["SolutionSummary"];
/** The Problem a Solution's card names, the first it was said to address. */
export type FirstProblem = components["schemas"]["FirstProblem"];
/** What a search found: one page of Solutions, the words as the API cleaned them, and whether
 * they are similar ones rather than matches. */
export type SolutionSearchResults =
  components["schemas"]["SolutionSearchResults"];
/** One page of the list of every Solution, and the Category and the Tag that narrowed it, if any. */
export type SolutionListPage = components["schemas"]["SolutionList"];
/** The second list of a Member's Public page: their Username, their Avatar, one page of the
 * Solutions they posted and how many Problems they did. */
export type PublicPageSolutions = components["schemas"]["PublicPageSolutions"];
/** One Solution in full, with the Problems it addresses that anyone can see. */
export type Solution = components["schemas"]["Solution"];
/** A Problem a Solution addresses, as the Solution's page lists it. */
export type AddressedProblem = components["schemas"]["AddressedProblem"];
/** What the sitemap lists from the Solutions: each visible one, by its address's parts and when it
 * last changed. */
export type SolutionSitemap = components["schemas"]["SolutionSitemap"];
/** The Solutions of a Problem, as its page lists them, and whether the Member may propose one. */
export type ProblemSolutions = components["schemas"]["ProblemSolutions"];
/** A Solution as the page of a Problem it addresses lists it. */
export type ProblemSolution = components["schemas"]["ProblemSolution"];
/** Whether the Member asking may propose a Solution now, and if not, why and for how long. */
export type ProposingState = components["schemas"]["ProposingState"];
/** Why the Member asking may propose no Solution now: a block or a limit. */
export type ProposingRefusal = components["schemas"]["ProposingRefusal"];
/** The outcome codes that refuse a step of proposing a Solution at the block of a Problem's page. */
export type ProposingCode = components["schemas"]["ProposingCode"];
/** The outcome codes the API sends the browser to the second step with, as `error`. */
export type ProposalPageError = components["schemas"]["ProposalPageError"];
/** The same, to a Solution's edit page. */
export type SolutionEditPageError =
  components["schemas"]["SolutionEditPageError"];
/** The same, to the first step of posting a Solution from its Repository. */
export type SolutionPostingPageError =
  components["schemas"]["SolutionPostingPageError"];
/** The same, to the form it leads to. */
export type SolutionPostingFormPageError =
  components["schemas"]["SolutionPostingFormPageError"];
/** Why what a form of a Solution holds was refused, a group of codes the set of every such form nests. */
export type SolutionFieldsCode = components["schemas"]["SolutionFieldsCode"];
/** Why the new Problem written in a Solution's form was refused, a group SolutionPostingFormPageError
 * nests. */
export type NewProblemCode = components["schemas"]["NewProblemCode"];
/** Those of a rule a Solution's text breaks, a group SolutionFieldsCode nests. */
export type SolutionTextCode = components["schemas"]["SolutionTextCode"];
/** Why the check of a Repository was refused, a group the first steps nest. */
export type RepositoryCheckCode = components["schemas"]["RepositoryCheckCode"];
/** Why a Repository checked before cannot be posted, a group the first steps nest too. */
export type UnusableRepositoryCode =
  components["schemas"]["UnusableRepositoryCode"];
/** Why the second step cannot go on, UnusableRepositoryCode included, which the step's read answers
 * too. */
export type ProposalRefusal = components["schemas"]["ProposalRefusal"];
/** The caps on saying that a Solution addresses a Problem, another. */
export type StatementCapCode = components["schemas"]["StatementCapCode"];
/** The outcome codes that refuse "Quitar de este Problema". */
export type WithdrawalCode = components["schemas"]["WithdrawalCode"];
/** The outcome codes the API sends the browser to a Solution's page with, as `error` and `aviso`. */
export type SolutionPageError = components["schemas"]["SolutionPageError"];
export type SolutionPageNotice = components["schemas"]["SolutionPageNotice"];
/** Those that refuse a Problem picked at the block of that page, a group of codes it nests. */
export type AddressingCode = components["schemas"]["AddressingCode"];
/** Why the Problem chosen on the site for a Solution was refused, another, which the form that
 * starts from a Repository receives too. */
export type ProblemChoiceCode = components["schemas"]["ProblemChoiceCode"];
/** What the second step of proposing a Solution shows, or why it cannot go on. */
export type Proposal = components["schemas"]["Proposal"];
/** Whether the Member asking may post a Solution that starts from its Repository, the wait until
 * they may check one more, and the Categories. */
export type SolutionPostingState =
  components["schemas"]["SolutionPostingState"];
/** The Solution a Repository already is, as the second step shows it. */
export type ProposedSolution = components["schemas"]["ProposedSolution"];
/** A public Repository, as its host described it when a Member checked it. */
export type Repository = components["schemas"]["Repository"];

// Where the block "Proponer una Solución" posts the address of a Repository. The browser itself
// makes that request, to a path of the site which Next forwards to the API (ADR 0003), so it is
// not a call made from here; typing it as a path of the contract makes a renamed route a type
// error.
const CHECK_REPOSITORY_PATH =
  "/api/v1/problems/{number}/solutions/check" satisfies keyof paths;

/** Where the block on the page of the Problem with the public `number` posts an address. */
export function checkRepositoryPath(number: number): string {
  return CHECK_REPOSITORY_PATH.replace("{number}", String(number));
}

/**
 * Where the page that starts a Solution from its Repository posts the address, which the browser
 * itself requests as it does the block's form.
 */
export const CHECK_STANDALONE_REPOSITORY_PATH =
  "/api/v1/solutions/check" satisfies keyof paths;

/** Where the form of that way in posts the Solution, which the browser itself requests too. */
export const POST_STANDALONE_SOLUTION_PATH =
  "/api/v1/solutions" satisfies keyof paths;

/** The page of that form, which its search of the Problem comes back to, and the API's refusals. */
export const SOLUTION_POSTING_FORM_PATH = "/publicar/solucion/formulario";

/** The page where posting a Solution starts, from its Repository and no Problem's page. */
export const SOLUTION_POSTING_PATH = "/publicar/solucion";

/** That page with the outcome code it is to tell of, as the API's own 303 writes it. */
export function solutionPostingErrorPath(
  error: SolutionPostingPageError,
): string {
  return `${SOLUTION_POSTING_PATH}?${new URLSearchParams({ error }).toString()}`;
}

/**
 * The login page, told to come back to where posting a Solution starts: a destination the API
 * keeps, and the one it sends a logged-out address to.
 */
export const LOG_IN_TO_POST_SOLUTION = "/entrar?destino=publicar-solucion";

// Where the second step's form posts a Solution, and where its confirmation and the button that
// undoes it post, which the browser itself requests as it does the block's form.
const POST_SOLUTION_PATH =
  "/api/v1/problems/{number}/solutions" satisfies keyof paths;
const SAY_IT_ADDRESSES_PATH =
  "/api/v1/problems/{number}/solutions/{solution}/address" satisfies keyof paths;
const WITHDRAW_STATEMENT_PATH =
  "/api/v1/problems/{number}/solutions/{solution}/withdraw" satisfies keyof paths;

/** Where the form that posts a Solution for the Problem with the public `number` posts. */
export function postSolutionPath(number: number): string {
  return POST_SOLUTION_PATH.replace("{number}", String(number));
}

/** Where "Enlazar con este Problema" posts, to say that the Solution addresses the Problem. */
export function sayItAddressesPath(number: number, solution: number): string {
  return SAY_IT_ADDRESSES_PATH.replace("{number}", String(number)).replace(
    "{solution}",
    String(solution),
  );
}

/** Where "Quitar de este Problema" posts, to undo that the Solution addresses the Problem. */
export function withdrawStatementPath(
  number: number,
  solution: number,
): string {
  return WITHDRAW_STATEMENT_PATH.replace("{number}", String(number)).replace(
    "{solution}",
    String(solution),
  );
}

/**
 * The block "Proponer una Solución" on a Problem's page, the first step, with the outcome code
 * it is to tell of, if any, and the number of the Solution that code is about, as the API's own 303
 * writes them.
 */
export function proposingBlockPath(
  problem: { number: number; slug: string },
  outcome?: { error: ProposingCode; solution?: number },
): string {
  if (!outcome) return `${problemPath(problem)}#proponer`;
  const { error, solution } = outcome;
  const query = new URLSearchParams({ error });
  if (solution !== undefined) query.set(ADDRESSING_SOLUTION, String(solution));
  return `${problemPath(problem)}?${query.toString()}#proponer`;
}

/**
 * The second step of proposing the Repository at the address `repository` for a Problem, which
 * hangs from the address of its page; the API sends a checked Repository to the same address.
 */
export function proposalPath(
  problem: { number: number; slug: string },
  repository: string,
): string {
  return `${problemPath(problem)}/proponer?${REPOSITORY_PARAMETER}=${encodeURIComponent(repository)}`;
}

/** The parameter of a second step's address that names its Repository. */
export const REPOSITORY_PARAMETER = "repositorio";

/** The address the second step reads in `repositorio`; one missing or repeated is no address, so
 * no check is found by it. */
export function repositoryIn({
  [REPOSITORY_PARAMETER]: repository,
}: Record<string, string | string[] | undefined>): string {
  return typeof repository === "string" ? repository : "";
}

/** A Repository's address without its scheme, as the site shows it: "github.com/owner/name". */
export function repositoryAddress({ host, path }: Repository): string {
  return `${host}/${path}`;
}

/** A Repository's whole address, which a link leads to and the second step's form sends. */
export function repositoryUrl(repository: Repository): string {
  return `https://${repositoryAddress(repository)}`;
}

/**
 * The address of a Solution's page (ADR 0018): its number and the slug of its current name, or
 * the bare number when the slug is empty, as `problemPath` builds a Problem's. Every link to a
 * Solution is built here.
 */
export function solutionPath({
  number,
  slug,
}: {
  number: number;
  slug: string;
}): string {
  return slug ? `/soluciones/${number}-${slug}` : `/soluciones/${number}`;
}

// Where a Solution's edit form and the confirmation of its removal post, which the browser itself
// requests as it does the block's form.
const EDIT_SOLUTION_PATH =
  "/api/v1/solutions/{number}/edit" satisfies keyof paths;
const REMOVE_SOLUTION_PATH =
  "/api/v1/solutions/{number}/remove" satisfies keyof paths;

/** Where the edit form of the Solution with the public `number` posts. */
export function saveSolutionEditPath(number: number): string {
  return EDIT_SOLUTION_PATH.replace("{number}", String(number));
}

/** Where the confirmation of removing the Solution with the public `number` posts. */
export function confirmSolutionRemovalPath(number: number): string {
  return REMOVE_SOLUTION_PATH.replace("{number}", String(number));
}

// Where the block on a Solution's page posts the Problem picked, which the browser itself requests
// as it does the forms above.
const SAY_IT_ADDRESSES_ANOTHER_PATH =
  "/api/v1/solutions/{number}/address" satisfies keyof paths;

/** Where the block on the page of the Solution with the public `number` posts the Problem picked. */
export function sayItAddressesAnotherPath(number: number): string {
  return SAY_IT_ADDRESSES_ANOTHER_PATH.replace("{number}", String(number));
}

/**
 * The block on a Solution's page that says it addresses another Problem. Its search sends its
 * words here, a browser keeping the fragment when it writes a form's query.
 */
export function addressingBlockPath(solution: {
  number: number;
  slug: string;
}): string {
  return `${solutionPath(solution)}#otro-problema`;
}

/** The address of a Solution's edit page, which hangs from the address of its page. */
export function solutionEditFormPath(solution: {
  number: number;
  slug: string;
}): string {
  return `${solutionPath(solution)}/editar`;
}

/** The address of the page where a Solution's poster confirms removing it. */
export function solutionRemovalFormPath(solution: {
  number: number;
  slug: string;
}): string {
  return `${solutionPath(solution)}/eliminar`;
}

/**
 * The login page, told to come back to the Solution with the public `number` once logged in: the
 * destination the API sends a logged-out Vote, edit or removal to.
 */
export function logInToSolutionPath(number: number): string {
  return `/entrar?destino=solucion-${number}`;
}

/**
 * The login page, told to come back to the block that proposes a Solution for the Problem with
 * the public `number`: a destination the API keeps, and the one it sends a logged-out address to.
 */
export function logInToProposePath(number: number): string {
  return `/entrar?destino=solucion-para-${number}`;
}

/**
 * The login page, told to come back to the block on the page of the Solution with the public
 * `number` that says it addresses another Problem: a destination the API keeps, and the one it
 * sends a logged-out statement to.
 */
export function logInToAddressPath(number: number): string {
  return `/entrar?destino=otro-problema-${number}`;
}

/**
 * The Solutions anyone can see that address the Problem with the public `number`, most voted first
 * and, among equals, the one it was said of first leading, and whether the Member whose request
 * is being rendered may propose another, the API knowing who asks from the cookies the client
 * forwards. Null when that person may see no Problem with the number, as `readProblem` answers it.
 *
 * Any other failure throws, so the error page renders rather than a page that would claim nobody
 * proposed a Solution.
 */
export async function readProblemSolutions(
  number: number,
): Promise<ProblemSolutions | null> {
  const { data, response } = await api.GET(
    "/api/v1/problems/{number}/solutions",
    { params: { path: { number } }, cache: "no-store" },
  );
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(
    `Reading the Solutions of Problem ${number} answered ${response.status}`,
  );
}

/**
 * What the second step of proposing the Repository at the address `repository` for the Problem
 * with the public `number` shows the Member whose request is being rendered: the answer its host
 * gave them in the first step, since no host is asked here. Null when nobody can see a Problem
 * with the number, a Hidden one included, to its poster too. Any other failure throws, so the
 * error page renders.
 */
export async function readProposal(
  number: number,
  repository: string,
): Promise<Proposal | null> {
  const { data, response } = await api.GET(
    "/api/v1/problems/{number}/solutions/proposal",
    {
      params: { path: { number }, query: { repository } },
      cache: "no-store",
    },
  );
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(
    `Reading a proposal for Problem ${number} answered ${response.status}`,
  );
}

/**
 * Whether the Member whose request is being rendered may post a Solution now, from the same checks
 * a post runs, so the pages that start from its Repository say so before they write.
 *
 * Any failure throws, so the error page renders rather than a field the check would refuse.
 */
export async function readSolutionPostingState(): Promise<SolutionPostingState> {
  const { data, response } = await api.GET("/api/v1/solutions/posting", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(
      `Reading the posting state of Solutions answered ${response.status}`,
    );
  }
  return data;
}

/**
 * What the form of a Solution that starts from the Repository at the address `repository` shows
 * the Member whose request is being rendered, as `readProposal` does for a Problem. Any failure
 * throws, so the error page renders.
 */
export async function readStandaloneProposal(
  repository: string,
): Promise<Proposal> {
  const { data, response } = await api.GET("/api/v1/solutions/proposal", {
    params: { query: { repository } },
    cache: "no-store",
  });
  if (!data) {
    throw new Error(
      `Reading a proposal with no Problem answered ${response.status}`,
    );
  }
  return data;
}

/**
 * The Solution with the public `number`, or null when the person whose request is being rendered
 * may see no Solution with it. A Hidden one is read only by the Member it was posted by, the API
 * knowing who asks from the cookies the client forwards, and comes marked `hidden`.
 *
 * Only the API's 404 is null; any other failure throws, so the error page renders rather than
 * a 404 that would claim the Solution does not exist.
 */
export async function readSolution(number: number): Promise<Solution | null> {
  const { data, response } = await api.GET("/api/v1/solutions/{number}", {
    params: { path: { number } },
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(`Reading Solution ${number} answered ${response.status}`);
}

/**
 * The address of the Solutions on a Member's Public page (ADR 0021), below the page's own and
 * paged as it is: page 1 is the bare address, any later one adds `?pagina=N`.
 */
export function publicPageSolutionsPath(
  usernameFolded: string,
  page = 1,
): string {
  const path = `${publicPagePath(usernameFolded)}/soluciones`;
  return page === 1 ? path : `${path}?pagina=${page}`;
}

/**
 * Page `page` of the Solutions posted by the Member whose Username is `username` in any spelling,
 * 20 to a page, newest first, or null when no Member has that Username, as `readPublicPage`
 * answers it. The API lists and counts their Hidden Solutions only to themselves.
 *
 * Only the API's 404 is null; any other failure throws, so the error page renders rather than
 * a 404 that would claim the Member does not exist.
 */
export async function readPublicPageSolutions(
  username: string,
  page: number,
): Promise<PublicPageSolutions | null> {
  const { data, response } = await api.GET(
    "/api/v1/members/{username}/solutions",
    {
      params: { path: { username }, query: { page } },
      cache: "no-store",
    },
  );
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(
    `Reading the Solutions of a Public page answered ${response.status}`,
  );
}

/**
 * What the sitemap lists from the Solutions: every visible one, in order of number.
 *
 * Any failure throws, so the sitemap fails rather than tell search engines that the Solutions it
 * left out are gone.
 */
export async function readSolutionSitemap(): Promise<SolutionSitemap> {
  const { data, response } = await api.GET("/api/v1/solutions/sitemap", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(
      `Listing the sitemap's Solutions answered ${response.status}`,
    );
  }
  return data;
}

/**
 * The Categories that hold a Solution anyone can see, in the list's order, which the row above
 * the list of Solutions links to.
 *
 * Any failure throws, so the error page renders rather than a row that would claim no Category
 * holds one.
 */
export async function listSolutionCategories(): Promise<Category[]> {
  const { data, response } = await api.GET("/api/v1/solutions/categories", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(
      `Listing the Categories of Solutions answered ${response.status}`,
    );
  }
  return data;
}

/**
 * Page `page` of the list of every Solution anyone can see, in `order`, 20 to a page, narrowed
 * to those filed under the Category and carrying the Tag `narrowing` names; the answer names both
 * as the API reads them. The session, in the cookies the client forwards, fills `votedByMe` alone.
 * Null when the API answers 404: a Category it does not hold, or a Tag no visible Solution carries.
 *
 * Any other failure throws, so the error page renders rather than a page claiming there is no
 * Solution.
 */
export async function listSolutions(
  order: ListOrder,
  page: number,
  narrowing: ListNarrowing = {},
): Promise<SolutionListPage | null> {
  const { data, response } = await api.GET("/api/v1/solutions", {
    params: { query: { order, page, ...narrowing } },
    cache: "no-store",
  });
  if (response.status === 404) return null;
  if (!data) {
    throw new Error(`Listing Solutions answered ${response.status}`);
  }
  return data;
}

/**
 * Page `page` of the Solutions that hold every word of `words`, best match first, 20 to a page,
 * or the similar Solutions when none matches exactly. The session, in the cookies the
 * client forwards, fills `votedByMe` alone. The words travel in the query string, which neither the site's log nor the
 * API's records.
 *
 * Any failure throws, a search that ran out of time included, so the error page renders rather
 * than a page claiming nothing was found.
 */
export async function searchSolutions(
  words: string,
  page: number,
): Promise<SolutionSearchResults> {
  const { data, response } = await api.GET("/api/v1/solutions/search", {
    params: { query: { q: words, page } },
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Searching Solutions answered ${response.status}`);
  }
  return data;
}
