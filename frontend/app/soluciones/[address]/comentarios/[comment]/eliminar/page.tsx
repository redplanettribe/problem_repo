import type { Metadata } from "next";
import {
  CommentRemoval,
  commentRemovalMetadata,
} from "@/components/comment-removal";
import { removableCommentAt } from "@/lib/comment-thread";

type Props = PageProps<"/soluciones/[address]/comentarios/[comment]/eliminar">;

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { address, comment } = await params;
  await removableCommentAt("solution", address, comment);
  return commentRemovalMetadata();
}

// The page that confirms removing one Comment under a Solution, at the Comment's address followed by
// /eliminar.
export default async function CommentRemovalPage({ params }: Props) {
  const { address, comment } = await params;
  const removed = await removableCommentAt("solution", address, comment);
  return <CommentRemoval removed={removed} />;
}
