import type { components, paths } from "../api-types";
import { type CommentedPost, commentPath } from "./comments";
import { problemPath } from "./problems";
import { solutionPath } from "./solutions";

/** Why the API refused a Report, as every form that sends one receives it. */
export type ReportPageError = components["schemas"]["ReportPageError"];

// Where each Report form posts. The browser itself makes that request, to a path of the site
// which Next forwards to the API (ADR 0003), so it is not a call made from here; typing it as a
// path of the contract makes a renamed route a type error.
const SEND_REPORT_PATH =
  "/api/v1/problems/{number}/reports" satisfies keyof paths;
const SEND_SOLUTION_REPORT_PATH =
  "/api/v1/solutions/{number}/reports" satisfies keyof paths;
const SEND_COMMENT_REPORT_PATH =
  "/api/v1/comments/{number}/reports" satisfies keyof paths;

/** Where the Report form about the Problem with the public `number` posts. */
export function sendReportPath(number: number): string {
  return SEND_REPORT_PATH.replace("{number}", String(number));
}

/** Where the Report form about the Solution with the public `number` posts. */
export function sendSolutionReportPath(number: number): string {
  return SEND_SOLUTION_REPORT_PATH.replace("{number}", String(number));
}

/** Where the Report form about the Comment with the public `number` posts. */
export function sendCommentReportPath(number: number): string {
  return SEND_COMMENT_REPORT_PATH.replace("{number}", String(number));
}

/** The address of a Problem's Report form, which hangs from the address of its page. */
export function reportFormPath(problem: {
  number: number;
  slug: string;
}): string {
  return `${problemPath(problem)}/reportar`;
}

/** The address of a Solution's Report form, which hangs from the address of its page. */
export function solutionReportFormPath(solution: {
  number: number;
  slug: string;
}): string {
  return `${solutionPath(solution)}/reportar`;
}

/** The address of the Report form of a Comment, which hangs from the one that keeps working. */
export function commentReportFormPath(
  post: CommentedPost,
  number: number,
): string {
  return `${commentPath(post, number)}/reportar`;
}
