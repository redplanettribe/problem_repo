/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Image already sized, so a plain <img> points at its route. */
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { type PostImage, smallImagePath } from "@/lib/api/images";

/**
 * The confirmation page of deleting one Image of a Problem or a Solution, shaped like the page
 * that removes a post, the same for both but for the copy of `namespace`, since a Problem says
 * "foto" where a Solution says "imagen": what is deleted, the Image small so the poster sees it
 * is the one they meant, and that deleting cannot be undone, so a stray click deletes nothing.
 * Opening it changes nothing; "Sí, eliminar" does, and "Cancelar" goes back to the post.
 */
export async function ImageDeletion({
  namespace,
  title,
  image,
  alt,
  action,
  cancelHref,
}: {
  namespace: "ImageDeletionPage" | "SolutionImageDeletionPage";
  /** The post's title or name. */
  title: string;
  image: PostImage;
  /** The Image's alt text, as its post's page gives it. */
  alt: string;
  /** Where "Sí, eliminar" posts, the API's route that deletes this Image. */
  action: string;
  cancelHref: string;
}) {
  const t = await getTranslations(namespace);
  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("question", { title })}</p>
      </header>
      {/* The stored width and height give it its shape before it loads; the stylesheet gives
          it its small size. */}
      <img
        className="image-to-delete"
        src={smallImagePath(image.key)}
        alt={alt}
        width={image.width}
        height={image.height}
      />
      {/* A plain form the browser itself posts to the Rust API, which deletes the Image and
          answers 303 to the post's page; it works without JavaScript. A second press deletes
          nothing more and lands on the post. */}
      <form className="form" method="post" action={action}>
        <button type="submit">{t("confirm")}</button>
      </form>
      <div className="form-links">
        <Link href={cancelHref}>{t("cancel")}</Link>
      </div>
    </main>
  );
}
