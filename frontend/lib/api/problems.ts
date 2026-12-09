import type { components } from "../api-types";
import { api } from "./client";

export type Problem = components["schemas"]["Problem"];

/**
 * The first page of Problems, newest first.
 *
 * A network failure rejects and an error status throws. Either way the error page renders,
 * because an empty list would claim there are no Problems.
 */
export async function listProblems(): Promise<Problem[]> {
  const { data, response } = await api.GET("/api/v1/problems", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`Listing Problems answered ${response.status}`);
  }
  return data.items;
}
