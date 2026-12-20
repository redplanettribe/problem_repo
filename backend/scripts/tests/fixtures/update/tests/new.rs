fn arrange() {
    query("UPDATE sessions SET created_at = now()");
}
