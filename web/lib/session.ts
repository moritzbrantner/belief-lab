import { useSyncExternalStore } from "react";

let token: string | null | undefined;

/**
 * The session token of `cargo run -- workbench`. The command prints it in the address fragment,
 * so it never reaches a server log or shared storage. The public site has none.
 */
export function sessionToken() {
  if (typeof window === "undefined") return null;
  token ??= new URLSearchParams(window.location.hash.slice(1)).get("token");
  return token;
}

const never = () => () => {};

export const useSessionToken = () => useSyncExternalStore(never, sessionToken, () => null);
