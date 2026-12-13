// The relay for phones as controllers (since Fight v0.11.2). A phone and
// the page showing the fight talk straight to each other when the network
// lets them; when it does not, Cloudflare's TURN relay passes their
// messages along. On 2026-12-13 a phone on the same home Wi-Fi as the
// laptop never linked: the router does not pass traffic aimed at the
// home's public address back inside, the laptop's browser gives its own
// address only as a made-up .local name, and the relay servers PeerJS
// lists by default no longer exist. The relay's passwords last a day, and
// only a server that holds the relay's key can make them: the Worker in
// relay/ (relay/worker.js). Without an answer from it, a phone can still
// link straight where the network lets it.
//
// With ?relay in the page's address, every link goes through the relay,
// to check it (phones.js passes it on to the phones' page).
(function () {
  "use strict";

  // The Worker that hands out the relay's passwords (relay/worker.js).
  const PASSWORDS_URL = "https://fight-relay.azizjonkasimov.workers.dev/";
  // How long a page waits for them before it links without the relay.
  const WAIT_MS = 4000;
  // Without the relay: servers that tell a device its public address, so
  // that two devices can still try to reach each other straight.
  const STUN_ONLY = [
    { urls: "stun:stun.cloudflare.com:3478" },
    { urls: "stun:stun.l.google.com:19302" }
  ];
  const relayOnly = new URLSearchParams(location.search).has("relay");

  function settings(servers) {
    const config = { iceServers: servers };
    if (relayOnly) {
      config.iceTransportPolicy = "relay";
    }
    return config;
  }

  // The settings for new links, as PeerJS takes them in its `config`
  // option: { relay: whether the relay's servers are in them, config }.
  function config() {
    const stop = typeof AbortController === "function" ? new AbortController() : null;
    const timer = setTimeout(function () {
      if (stop) {
        stop.abort();
      }
    }, WAIT_MS);
    return fetch(PASSWORDS_URL, { cache: "no-store", signal: stop ? stop.signal : undefined })
      .then(function (response) {
        if (!response.ok) {
          throw new Error("the relay's passwords: HTTP " + response.status);
        }
        return response.json();
      })
      .then(function (answer) {
        if (!answer || !Array.isArray(answer.iceServers) || answer.iceServers.length === 0) {
          throw new Error("the relay's passwords: no servers");
        }
        return { relay: true, config: settings(answer.iceServers) };
      })
      .catch(function (error) {
        console.warn("relay:", error && error.message ? error.message : error);
        return { relay: false, config: settings(STUN_ONLY) };
      })
      .then(function (result) {
        clearTimeout(timer);
        return result;
      });
  }

  window.fightRelay = { config: config, relayOnly: relayOnly };
})();
