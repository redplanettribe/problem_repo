import type { components, paths } from "../api-types";
import { api } from "./client";

/** The Solutions of a Problem, as its page lists them, and whether the Member may propose one. */
export type ProblemSolutions = components["schemas"]["ProblemSolutions"];
/** A Solution as the page of a Problem it addresses lists it. */
export type ProblemSolution = components["schemas"]["ProblemSolution"];
/** A public Repository: its host, its path there and the licence the host detects, if any. */
export type Repository = components["schemas"]["Repository"];
/** Whether the Member asking may propose a Solution now, and if not, why and for how long. */
export type ProposingState = components["schemas"]["ProposingState"];
/** Why the Member asking may propose no Solution now: a block or a limit. */
export type ProposingRefusal = components["schemas"]["ProposingRefusal"];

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

/**
 * The login page, told to come back to the block that proposes a Solution for the Problem with
 * the public `number`: a destination the API keeps, and the one it sends a logged-out address to.
 */
export function logInToProposePath(number: number): string {
  return `/entrar?destino=solucion-para-${number}`;
}

/**
 * The Solutions anyone can see that address the Problem with the public `number`, the one it was
 * said of first leading, and whether the Member whose request is being rendered may propose
 * another, the API knowing who asks from the cookies the client forwards. Null when that person
 * may see no Problem with the number, as `readProblem` answers it.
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
