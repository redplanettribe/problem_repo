import type { components, paths } from "../api-types";
import { api } from "./client";
import { logInToProblemPath, problemPath } from "./problems";
import { logInToSolutionPath, solutionPath } from "./solutions";

/**
 * One page of the thread of a Post: the Comments directly under it and the lines in the place of
 * a removed one and of a Hidden one, told apart by their `kind`, each with its Replies.
 */
export type ThreadPage = components["schemas"]["ThreadPage"];
/** The order a thread reads in: most voted first, the default, or newest first. */
export type ThreadOrder = components["schemas"]["ThreadOrder"];
/** A Comment, a Reply or not; `hidden` is true only to its own Member, who alone is sent one. */
export type Comment = components["schemas"]["Comment"];
/** A stretch of a Comment's text: plain, or an address that is a link. */
export type TextPiece = components["schemas"]["TextPiece"];
/** The Post a Comment is under: its kind, and the number and slug its address is built from. */
export type CommentedPost = components["schemas"]["CommentedPost"];
/** A Comment as its Member finds it on their own list; `post` is null when they see it no more. */
export type OwnComment = components["schemas"]["OwnComment"];
/** One of them, with how many Votes go when they remove it, which the list does not say. */
export type OwnCommentToRemove = components["schemas"]["OwnCommentToRemove"];
/** One page of that list, with how many Comments it holds across every page. */
export type OwnCommentsPage = components["schemas"]["Page_OwnComment"];
/**
 * One Comment read by its number: its Post, the page of the thread that holds it, its text, and the
 * Votes stored on it, which only its own Member is told: null to anyone else.
 */
export type SingleComment = components["schemas"]["SingleComment"];

/**
 * The outcome codes about Comments, which the pages of a Problem and of a Solution both receive:
 * why one was not written, as `error`, and that one was, or was edited or removed, as `aviso`.
 */
export type CommentCode = components["schemas"]["CommentCode"];
export type CommentNoticeCode = components["schemas"]["CommentNoticeCode"];
/** What the list of a Member's own Comments receives as `aviso`. */
export type OwnCommentsPageNotice =
  components["schemas"]["OwnCommentsPageNotice"];
/** Why an edit of a Comment was refused, which its edit page receives as `error`. */
export type CommentEditPageError =
  components["schemas"]["CommentEditPageError"];
/**
 * Whether the Member asking may write now, and why not: Blocked, or at a limit, with its wait. The
 * limit by the minute is judged only when a Comment is sent, so it is never said here.
 */
export type CommentingState = components["schemas"]["CommentingState"];

/** The order whose address names none: that of a Comment's own address, and of every page about one. */
export const DEFAULT_THREAD_ORDER = "votos" satisfies ThreadOrder;

/** The id of the thread on its Post's page, which an address names as its fragment. */
export const THREAD_ANCHOR = "comentarios";

/** The id on its Post's page of the Comment with the public `number`. */
export function commentAnchor(number: number): string {
  return `comentario-${number}`;
}

/** The id of the form at the end of a thread, which the API names as a fragment, as the one below. */
export const COMMENT_FORM_ANCHOR = "comentar";

/** The id of the form that answers the Comment with the public `number`, right under it. */
export function replyFormAnchor(number: number): string {
  return `responder-${number}`;
}

// Where the forms of a thread post, typed as those of a Report are (reports.ts).
const WRITE_COMMENT_PATHS = {
  problem: "/api/v1/problems/{number}/comments",
  solution: "/api/v1/solutions/{number}/comments",
} as const satisfies Record<CommentedPost["kind"], keyof paths>;
const WRITE_REPLY_PATH =
  "/api/v1/comments/{number}/replies" satisfies keyof paths;
const SAVE_EDIT_PATH = "/api/v1/comments/{number}/edit" satisfies keyof paths;
const REMOVE_PATH = "/api/v1/comments/{number}/remove" satisfies keyof paths;

/** Where the form at the end of the thread of `post` posts. */
export function writeCommentPath({ kind, number }: CommentedPost): string {
  return WRITE_COMMENT_PATHS[kind].replace("{number}", String(number));
}

/** Where the form that answers the Comment with the public `number`, a Reply or not, posts. */
export function writeReplyPath(number: number): string {
  return WRITE_REPLY_PATH.replace("{number}", String(number));
}

/** Where the edit form of the Comment with the public `number`, a Reply or not, posts. */
export function saveCommentEditPath(number: number): string {
  return SAVE_EDIT_PATH.replace("{number}", String(number));
}

/** Where "Sí, eliminar" posts, for the Comment with the public `number`, a Reply or not. */
export function removeCommentPath(number: number): string {
  return REMOVE_PATH.replace("{number}", String(number));
}

// The destinations of a thread are written after that of its Post.
function logInToPostPath({ kind, number }: CommentedPost): string {
  return kind === "problem"
    ? logInToProblemPath(number)
    : logInToSolutionPath(number);
}

/**
 * The login page, told to come back to the form at the end of the thread of `post` once logged in:
 * a destination the API keeps, and the one it sends a logged-out Comment to.
 */
export function logInToCommentPath(post: CommentedPost): string {
  return `${logInToPostPath(post)}-comentar`;
}

/**
 * The login page, told to come back to the Comment with the public `answered`, a Reply or not,
 * under `post`: a destination the API keeps, and the one it sends whoever answers that
 * Comment, votes for it, edits it or removes it while logged out.
 */
export function logInToReplyPath(
  post: CommentedPost,
  answered: number,
): string {
  return `${logInToPostPath(post)}-comentario-${answered}`;
}

const OWN_COMMENTS_PAGE = "/perfil/comentarios";

function postPath(post: CommentedPost): string {
  return post.kind === "problem" ? problemPath(post) : solutionPath(post);
}

/**
 * The address of page `page` of the thread of `post` in `order`, which is that of the Post's own page:
 * the bare address for page 1 of the default order, as in the lists, with `orden` for the other one and
 * `pagina` for any later page, as the API writes them.
 */
export function threadPath(
  post: CommentedPost,
  page: number,
  order: ThreadOrder = DEFAULT_THREAD_ORDER,
): string {
  const query = new URLSearchParams();
  if (order !== DEFAULT_THREAD_ORDER) query.set("orden", order);
  if (page !== 1) query.set("pagina", String(page));
  const path = postPath(post);
  return query.size === 0 ? path : `${path}?${query}`;
}

/**
 * Where the Comment with the public `number` is read now: page `page` of the thread of `post` in
 * `order`, at the Comment. The page can change, so an address to keep is `commentPath`.
 */
export function commentInThreadPath(
  post: CommentedPost,
  page: number,
  number: number,
  order?: ThreadOrder,
): string {
  return `${threadPath(post, page, order)}#${commentAnchor(number)}`;
}

/**
 * The address of a Comment that keeps working (ADR 0029), which hangs from the address of its
 * Post's page and redirects to where the Comment is read.
 */
export function commentPath(post: CommentedPost, number: number): string {
  return `${postPath(post)}/comentarios/${number}`;
}

/** The address of the edit page of the Comment with the public `number`, which the API names too. */
export function commentEditFormPath(
  post: CommentedPost,
  number: number,
): string {
  return `${commentPath(post, number)}/editar`;
}

/** The address of the page that confirms removing the Comment with the public `number`. */
export function commentRemovalFormPath(
  post: CommentedPost,
  number: number,
): string {
  return `${commentPath(post, number)}/eliminar`;
}

/** The address of page `page` of the Member's own list of the Comments they wrote. */
export function ownCommentsPath(page = 1): string {
  return page === 1 ? OWN_COMMENTS_PAGE : `${OWN_COMMENTS_PAGE}?pagina=${page}`;
}

/**
 * The address of the page that confirms removing the Comment with the public `number` from page `page`
 * of that list, which it returns to. It names no Post, since the Member may not see that any more.
 */
export function ownCommentRemovalFormPath(
  number: number,
  page: number,
): string {
  const path = `${OWN_COMMENTS_PAGE}/${number}/eliminar`;
  return page === 1 ? path : `${path}?pagina=${page}`;
}

/**
 * Page `page` of the thread of `post` in `order`, 20 Comments and lines in the place of one, each
 * with its Replies, or null when the person whose request is being rendered may see no such Post, the
 * API knowing who asks from the cookies the client forwards. The pages are counted for them. A
 * page past the last comes with no Comments, and `totalPages` says which the last one is.
 *
 * Only the API's 404 is null; any other failure throws, so the error page renders rather than a
 * page that would claim nobody commented.
 */
export async function readThread(
  { kind, number }: Pick<CommentedPost, "kind" | "number">,
  page: number,
  order: ThreadOrder = DEFAULT_THREAD_ORDER,
): Promise<ThreadPage | null> {
  const request = {
    params: { path: { number }, query: { page, orden: order } },
    cache: "no-store",
  } as const;
  const { data, response } =
    kind === "problem"
      ? await api.GET("/api/v1/problems/{number}/comments", request)
      : await api.GET("/api/v1/solutions/{number}/comments", request);
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(
    `Reading the thread of the ${kind} ${number} answered ${response.status}`,
  );
}

/**
 * The Comment with the public `number`, or null when the person whose request is being rendered
 * may see none with it. Only the API's 404 is null; any other failure throws, as `readThread`.
 */
export async function readComment(
  number: number,
): Promise<SingleComment | null> {
  const { data, response } = await api.GET("/api/v1/comments/{number}", {
    params: { path: { number } },
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(`Reading Comment ${number} answered ${response.status}`);
}

/**
 * Page `page` of the Comments the Member logged in wrote, newest first, or null when nobody is logged
 * in. A page past the last comes with none. Only the API's 401 is null; any other failure throws, as
 * `readThread`.
 */
export async function readOwnComments(
  page: number,
): Promise<OwnCommentsPage | null> {
  const { data, response } = await api.GET("/api/v1/me/comments", {
    params: { query: { page } },
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 401) return null;
  throw new Error(`Reading the Member's Comments answered ${response.status}`);
}

/**
 * The Comment with the public `number` as that list has it, with its Votes, or null when the Member
 * logged in wrote none with it. Only the API's 404 is null; any other failure throws, as `readThread`.
 */
export async function readOwnComment(
  number: number,
): Promise<OwnCommentToRemove | null> {
  const { data, response } = await api.GET("/api/v1/me/comments/{number}", {
    params: { path: { number } },
    cache: "no-store",
  });
  if (data) return data;
  if (response.status === 404) return null;
  throw new Error(`Reading own Comment ${number} answered ${response.status}`);
}
