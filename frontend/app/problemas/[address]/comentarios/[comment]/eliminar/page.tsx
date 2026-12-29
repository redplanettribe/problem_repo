import type { Metadata } from "next";
import {
  CommentRemoval,
  commentRemovalMetadata,
} from "@/components/comment-removal";
import { removableCommentAt } from "@/lib/comment-thread";

type Props = PageProps<"/problemas/[address]/comentarios/[comment]/eliminar">;

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { address, comment } = await params;
  await removableCommentAt("problem", address, comment);
  return commentRemovalMetadata();
}

// The page that confirms removing one Comment under a Problem, at the Comment's address followed by
// /eliminar.
export default async function CommentRemovalPage({ params }: Props) {
  const { address, comment } = await params;
  const removed = await removableCommentAt("problem", address, comment);
  return <CommentRemoval removed={removed} />;
}
