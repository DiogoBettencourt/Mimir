// A stand-in for Discord. The Worker's requests to other servers arrive at `fetch` of this
// process, which `install` replaces. As at Discord, a code works once, and only with the secret,
// the address and the verifier that belong to it.

import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";

export const CLIENT = { DISCORD_CLIENT_ID: "client-id", DISCORD_CLIENT_SECRET: "client-secret" };

const codes = new Map();
const tokens = new Map();

/** The next answers, in place of the usual ones. */
export const broken = [];

/** The player agrees on Discord's page. Returns the address that Discord leads back to. */
export function agree(page, person) {
  const url = new URL(page);
  assert.equal(url.origin + url.pathname, "https://discord.com/oauth2/authorize");
  const values = Object.fromEntries(url.searchParams);
  assert.equal(values.response_type, "code");
  assert.equal(values.client_id, CLIENT.DISCORD_CLIENT_ID);
  assert.equal(values.scope, "identify");
  assert.equal(values.code_challenge_method, "S256");
  const code = randomUUID();
  codes.set(code, { person, back: values.redirect_uri, challenge: values.code_challenge });
  const back = new URL(values.redirect_uri);
  back.search = new URLSearchParams({ code, state: values.state, iss: "https://discord.com" });
  return back;
}

async function answer(request) {
  if (broken.length) return broken.shift();
  assert.match(request.headers.get("user-agent"), /^DiscordBot \(https:.+, .+\)$/);
  const { pathname } = new URL(request.url);
  if (pathname === "/api/v10/oauth2/token") {
    assert.equal(request.method, "POST");
    const form = Object.fromEntries(new URLSearchParams(await request.text()));
    const known = codes.get(form.code);
    codes.delete(form.code);
    const challenge = createHash("sha256").update(form.code_verifier).digest("base64url");
    const valid =
      form.grant_type === "authorization_code" &&
      form.client_id === CLIENT.DISCORD_CLIENT_ID &&
      form.client_secret === CLIENT.DISCORD_CLIENT_SECRET &&
      form.redirect_uri === known?.back &&
      challenge === known?.challenge;
    if (!valid) return Response.json({ error: "invalid_grant" }, { status: 400 });
    const token = randomUUID();
    tokens.set(token, known.person);
    return Response.json({ access_token: token, token_type: "Bearer", scope: "identify" });
  }
  assert.equal(pathname, "/api/v10/users/@me");
  const person = tokens.get(request.headers.get("authorization")?.replace("Bearer ", ""));
  return person ? Response.json(person) : Response.json({}, { status: 401 });
}

export function install() {
  const real = globalThis.fetch;
  globalThis.fetch = (input, init) => {
    const { hostname } = new URL(input.url ?? input);
    return hostname === "discord.com" ? answer(new Request(input, init)) : real(input, init);
  };
}
