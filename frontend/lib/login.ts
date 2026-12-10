// Where the browser posts to ask the Rust API for a Login code. A plain HTML form posts here,
// so it is a path of the site itself, which Next forwards to the API (ADR 0003).
export const SEND_LOGIN_CODE_ACTION = "/api/v1/login/codes";
