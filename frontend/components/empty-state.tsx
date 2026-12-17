import type { ReactNode } from "react";

// An empty list: the whole site with no Problem or no Solution yet, or a Category's list with
// none in it. A
// list of Problems has its call to action in its header, "Publicar un Problema"; one with none
// there, such as the list of Solutions, passes its own as `action`, under the body.
export function EmptyState({
  title,
  body,
  action,
}: {
  title: string;
  body?: string;
  action?: ReactNode;
}) {
  return (
    <section className="empty-state" aria-labelledby="empty-state-title">
      <svg
        className="empty-state-icon"
        viewBox="0 0 48 48"
        aria-hidden="true"
        focusable="false"
      >
        <rect x="8" y="6" width="32" height="36" rx="4" />
        <path d="M16 18h16M16 26h16M16 34h8" />
      </svg>
      <h2 id="empty-state-title">{title}</h2>
      {body && <p>{body}</p>}
      {action && <p className="empty-state-action">{action}</p>}
    </section>
  );
}
