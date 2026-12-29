import type { Metadata } from "next";
import {
  CommentEditForm,
  commentEditMetadata,
} from "@/components/comment-edit-form";
import { editableCommentAt } from "@/lib/comment-thread";

type Props = PageProps<"/problemas/[address]/comentarios/[comment]/editar">;

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { address, comment } = await params;
  await editableCommentAt("problem", address, comment);
  return commentEditMetadata();
}

// The edit page of one Comment under a Problem, at the Comment's address followed by /editar.
export default async function CommentEditPage({ params, searchParams }: Props) {
  const { address, comment } = await params;
  const [edited, query] = await Promise.all([
    editableCommentAt("problem", address, comment),
    searchParams,
  ]);
  return <CommentEditForm edited={edited} query={query} />;
}
