import type { Metadata } from "next";
import { notFound, redirect } from "next/navigation";
import { cache } from "react";
import { CommentText } from "@/components/comment-body";
import { PageOfTheForm } from "@/components/comment-forms";
import {
  CommentRemovalConfirmation,
  commentRemovalMetadata,
} from "@/components/comment-removal";
import { OwnCommentByline } from "@/components/own-comment-byline";
import {
  type OwnCommentToRemove,
  ownCommentsPath,
  readOwnComment,
} from "@/lib/api/comments";
import { currentMember } from "@/lib/api/members";
import { pageNumber } from "@/lib/page-number";
import { publicNumberIn } from "@/lib/post-number";

type Props = PageProps<"/perfil/comentarios/[comment]/eliminar">;

// The Comment the page is for, read once per request for the metadata and the page: one the Member
// logged in wrote, Hidden or not, whatever became of its Post, or the 404 page.
//
// The Member is read without asking for consent to the Privacy notice in force, as on the list.
const ownCommentAt = cache(
  async (segment: string): Promise<OwnCommentToRemove> => {
    if (!(await currentMember())) redirect("/entrar");
    const number = publicNumberIn(segment);
    const comment = number === null ? null : await readOwnComment(number);
    if (!comment) notFound();
    return comment;
  },
);

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  await ownCommentAt((await params).comment);
  return commentRemovalMetadata();
}

// The page that confirms removing a Comment from its Member's own list. It hangs from the list and not
// from the Comment's address, since that names the Post, which may be one the Member sees no more.
export default async function OwnCommentRemovalPage({
  params,
  searchParams,
}: Props) {
  const [{ comment: segment }, query] = await Promise.all([
    params,
    searchParams,
  ]);
  const comment = await ownCommentAt(segment);
  const page = pageNumber(query.pagina);
  return (
    <CommentRemovalConfirmation
      number={comment.number}
      replyCount={comment.replyCount}
      storedVotes={comment.storedVotes}
      pressedFrom={<PageOfTheForm page={page} />}
      cancelHref={ownCommentsPath(page)}
    >
      <OwnCommentByline comment={comment} />
      <CommentText text={comment.text} />
    </CommentRemovalConfirmation>
  );
}
