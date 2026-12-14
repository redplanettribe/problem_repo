// An empty list: the whole site with no Problem yet, or a Category's list with none in it. Its
// call to action is the list header's "Publicar un Problema", so it needs no button of its own.
export function EmptyState({ title, body }: { title: string; body?: string }) {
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
    </section>
  );
}
