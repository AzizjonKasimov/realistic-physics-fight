// The Fight page's relay passwords (since Fight v0.11.2). A phone and the
// page showing the fight talk straight to each other when the network lets
// them, and through Cloudflare's TURN relay when it does not (web/relay.js).
// The relay's passwords last a day, and only a server that holds the relay's
// key can make them, as Cloudflare's own guide does it
// (developers.cloudflare.com/realtime/turn/generate-credentials/): this
// Worker, which deploy.ps1 beside it puts on Cloudflare with the key as two
// secrets. It answers only the game's own site and this PC, so another site
// cannot hand its visitors the relay.

// The game's site, and this PC for checks.
const SITE = "https://azizjonkasimov.github.io";
const LOCAL = /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/;
// How long the passwords last: a day (Cloudflare allows up to 48 hours).
const TTL_SECONDS = 24 * 60 * 60;

export default {
  async fetch(request, env) {
    const origin = request.headers.get("Origin") || "";
    if (origin !== SITE && !LOCAL.test(origin)) {
      return new Response("This relay serves only the Realistic Physics Fight page.\n", { status: 403 });
    }
    const headers = { "Access-Control-Allow-Origin": origin, Vary: "Origin", "Cache-Control": "no-store" };
    if (request.method === "OPTIONS") {
      return new Response(null, {
        status: 204,
        headers: { ...headers, "Access-Control-Allow-Methods": "GET", "Access-Control-Max-Age": "86400" },
      });
    }
    if (request.method !== "GET") {
      return new Response("Use GET.\n", { status: 405, headers });
    }
    const answer = await fetch(
      `https://rtc.live.cloudflare.com/v1/turn/keys/${env.TURN_KEY_ID}/credentials/generate-ice-servers`,
      {
        method: "POST",
        headers: { Authorization: `Bearer ${env.TURN_KEY_API_TOKEN}`, "Content-Type": "application/json" },
        body: JSON.stringify({ ttl: TTL_SECONDS }),
      },
    );
    if (!answer.ok) {
      // Cloudflare's reason goes to the Worker's log (wrangler tail), not to
      // the page.
      console.log(`generate-ice-servers: HTTP ${answer.status}: ${(await answer.text()).slice(0, 300)}`);
      return new Response(`The relay gave no passwords (HTTP ${answer.status}).\n`, { status: 502, headers });
    }
    const { iceServers } = await answer.json();
    return Response.json({ iceServers, ttl: TTL_SECONDS }, { headers });
  },
};
