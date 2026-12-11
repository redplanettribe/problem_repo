import type { components } from "../api-types";
import { api } from "./client";

export type Problem = components["schemas"]["Problem"];
/** A Problem as the list shows it: its excerpt, not its whole description. */
export type ProblemListItem = components["schemas"]["ProblemListItem"];

/**
 * The address of a Problem's page (ADR 0018): its number and the slug of its current title, or
 * the bare number when the slug is empty. Every link to a Problem and its canonical address
 * are built here, so no two of them can disagree.
 */
export function problemPath({
  number,
  slug,
}: Pick<Problem | ProblemListItem, "number" | "slug">): string {
  return slug ? `/problemas/${number}-${slug}` : `/problemas/${number}`;
}

/**
 * The first page of Problems, newest first.
 *
 * A network failure rejects and an error status throws. Either way the error page renders,
 * because an empty list would claim there are no Problems.
 */
export async function listProblems(): Promise<ProblemListItem[]> {
  const { data, response } = await api.GET("/api/v1/problems", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Listing Problems answered ${response.status}`);
  }
  return data.items;
}

/**
 * The Problem with the public `number`, or null when no Problem anyone may see has it.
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
