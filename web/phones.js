// Phones as controllers (since Fight v0.11). The start card's "Show the QR
// code" shows a code that opens pad.html on a phone. Up to two phones join,
// the first as the left fighter and the next as the right, and each sends
// what is held on its buttons to this page over WebRTC. PeerJS
// (peerjs.min.js) sets the link up: its free public server only introduces
// a phone to this page, and nothing the phone sends goes through it. The
// phone and this page talk straight to each other when the network lets
// them, and through Cloudflare's relay when it does not (relay.js), so a
// phone joins from any Wi-Fi or from mobile data.
//
// The game reads each phone as a controller with its fighter fixed
// (src/pads.rs, PadKind::Phone), through the page's controller records
// (index.html, gamePads), and asks for each player's name for its tag
// (src/page.rs, pad_name).
//
// Each phone hears the start card's Moves choice as it joins and whenever it
// changes (setMoves): with Moves: AI, whose fighters have no block, duck, or
// lean back yet, it shows only IN, BACK, JAB, and CROSS (pad.html), and the
// game takes no notice of a phone's block, duck, or lean back (src/pads.rs,
// phone_holds_left_out).
(function () {
  "use strict";

  // The game's slots for the phones, after the browser's controllers (from
  // 0) and the DualSenses the page drives itself (from 16): the left
  // fighter's phone, then the right fighter's.
  const FIRST_SLOT = 32;
  // The game's number for a phone (src/pads.rs, PadKind::from_code).
  const PHONE_KIND = 4;
  // What each bit of a phone's message means (pad.html, BUTTONS), turned
  // into the standard layout's buttons the game reads (src/pads.rs,
  // standard): a step in goes toward the other fighter, which is right for
  // the left fighter and left for the right one; lean back and duck are up
  // and down; jab, cross, and block are the left face button, the top one,
  // and R1.
  const STANDARD = { left: 2, top: 3, r1: 5, up: 12, down: 13, padLeft: 14, padRight: 15 };
  function standardButtons(side, held) {
    const toward = side === 0 ? STANDARD.padRight : STANDARD.padLeft;
    const away = side === 0 ? STANDARD.padLeft : STANDARD.padRight;
    const buttons = [toward, away, STANDARD.up, STANDARD.down, STANDARD.left, STANDARD.top, STANDARD.r1];
    let bits = 0;
    buttons.forEach(function (button, index) {
      if (held & (1 << index)) {
        bits |= 1 << button;
      }
    });
    return bits >>> 0;
  }
  // A phone not heard from for this long is taken as gone: pad.html sends
  // what is held whenever it changes and at least three times a second.
  const SILENT_MS = 3000;
  const SIDES = ["left", "right"];
  // As the game's tag shows a name (src/page.rs, clean_name).
  const NAME_LETTERS = 12;
  function cleanName(typed) {
    return String(typed || "").replace(/[^A-Za-z0-9 ]/g, "").replace(/\s+/g, " ").trim()
      .toUpperCase().slice(0, NAME_LETTERS).trim();
  }

  const players = [null, null];
  const watchers = [];
  let peer = null;
  // off, starting, ready, or failed; and what went wrong, in words.
  let state = "off";
  let problem = "";
  let joinUrl = "";
  // The moves the fighters make, as the start card has them: "classic", or
  // "ai" for the engine's movement AI (index.html tells it, setMoves).
  let moves = "classic";

  function snapshot() {
    return {
      state: state,
      problem: problem,
      joinUrl: joinUrl,
      players: players.map(function (player) { return player ? player.name : null; })
    };
  }
  function tell() {
    const now = snapshot();
    watchers.forEach(function (watch) {
      try {
        watch(now);
      } catch (error) {
        console.warn("phones:", error);
      }
    });
  }
  function event(name) {
    if (window.rpAnalytics && window.rpAnalytics.event) {
      window.rpAnalytics.event(name);
    }
  }
  function send(conn, message) {
    try {
      if (conn && conn.open) {
        conn.send(message);
      }
    } catch (error) {
      // The phone left while this was on its way.
    }
  }

  // A name for this page that phones can find it by, hard to guess.
  function newId() {
    const letters = "abcdefghijkmnpqrstuvwxyz23456789";
    const bytes = new Uint8Array(10);
    crypto.getRandomValues(bytes);
    let id = "rpfight-";
    bytes.forEach(function (byte) {
      id += letters[byte % letters.length];
    });
    return id;
  }

  // The relay's passwords last a day (relay.js), so a page left open takes
  // fresh ones for the links still to come every few hours.
  const FRESH_MS = 6 * 60 * 60 * 1000;
  let fresh = null;
  function keepFresh() {
    clearInterval(fresh);
    fresh = setInterval(function () {
      if (!peer || peer.destroyed) {
        clearInterval(fresh);
        return;
      }
      window.fightRelay.config().then(function (result) {
        // PeerJS reads these settings each time a phone links.
        if (result.relay && peer && !peer.destroyed) {
          peer.options.config = result.config;
        }
      });
    }, FRESH_MS);
  }

  // Starts listening for phones, once: the QR code shows once the public
  // server has given this page its name.
  function start() {
    if (state === "starting" || (peer && !peer.destroyed && state !== "failed")) {
      tell();
      return;
    }
    if (typeof Peer === "undefined" || !window.fightRelay) {
      state = "failed";
      problem = "The phone link did not load. Check this device's internet connection, then reload the page.";
      tell();
      return;
    }
    if (peer && !peer.destroyed) {
      peer.destroy();
    }
    state = "starting";
    problem = "";
    tell();
    window.fightRelay.config().then(function (result) {
      listen(result.config);
    });
  }

  // Listens under a new name, with the links' settings from relay.js.
  function listen(config) {
    peer = new Peer(newId(), { debug: 0, config: config });
    peer.on("open", function (id) {
      // A check that sends every link through the relay (?relay) sends the
      // phones' links through it too.
      const address = "pad.html?host=" + encodeURIComponent(id) + (window.fightRelay.relayOnly ? "&relay" : "");
      joinUrl = new URL(address, location.href).href;
      state = "ready";
      problem = "";
      tell();
      event("phones-shown");
      keepFresh();
    });
    peer.on("connection", accept);
    peer.on("disconnected", function () {
      // The public server lost this page: the phones that joined stay
      // connected, and new ones can join once it is back.
      if (peer && !peer.destroyed) {
        try {
          peer.reconnect();
        } catch (error) {
          // It tries again on the next drop.
        }
      }
    });
    peer.on("error", function (error) {
      const type = error && error.type;
      if (type === "unavailable-id") {
        // Another page took this name first: pick another.
        peer.destroy();
        listen(config);
        return;
      }
      const words = type === "browser-incompatible"
        ? "This browser cannot connect phones. Try Chrome, Edge, Safari or Firefox."
        : "Could not reach the server that introduces the phones. Check this device's internet connection, then press the button again.";
      if (state !== "ready") {
        state = "failed";
      }
      problem = words;
      tell();
    });
  }

  // A phone that opened the link: it plays the first fighter free, or
  // hears that both are taken.
  function accept(conn) {
    let side = -1;
    conn.on("data", function (message) {
      if (!message || typeof message !== "object") {
        return;
      }
      if (message.t === "join" && side < 0) {
        side = players[0] === null ? 0 : players[1] === null ? 1 : -1;
        if (side < 0) {
          send(conn, { t: "full" });
          setTimeout(function () { conn.close(); }, 1000);
          return;
        }
        players[side] = {
          conn: conn,
          name: cleanName(message.name) || "PLAYER " + (side + 1),
          held: 0,
          heard: performance.now()
        };
        send(conn, { t: "hello", side: SIDES[side], name: players[side].name, moves: moves });
        event("phone-joined");
        tell();
      } else if (message.t === "s" && side >= 0 && players[side] && players[side].conn === conn) {
        players[side].held = (Number(message.b) | 0) & 127;
        players[side].heard = performance.now();
      }
    });
    function leave() {
      if (side >= 0 && players[side] && players[side].conn === conn) {
        players[side] = null;
        tell();
      }
    }
    conn.on("close", leave);
    conn.on("error", leave);
  }

  // For the game each frame: a controller record for each phone (index.html,
  // gamePads), in the standard layout, with the fighter it plays.
  function records() {
    const now = performance.now();
    const list = [];
    players.forEach(function (player, side) {
      if (!player) {
        return;
      }
      if (now - player.heard > SILENT_MS) {
        try {
          player.conn.close();
        } catch (error) {
          // Already gone.
        }
        players[side] = null;
        tell();
        return;
      }
      list.push({
        slot: FIRST_SLOT + side, kind: PHONE_KIND, standard: true, fighter: side + 1,
        buttons: standardButtons(side, player.held), axes: [0, 0, 0, 0], triggers: [0, 0]
      });
    });
    return list;
  }

  // A rumble the game asks of a phone's slot: the phone vibrates, where it
  // can (Android; iPhones cannot). Whether the slot was a phone's.
  function rumble(slot, strong, weak, ms) {
    const side = slot - FIRST_SLOT;
    if (side !== 0 && side !== 1) {
      return false;
    }
    const player = players[side];
    if (player && Math.max(strong, weak) > 0) {
      send(player.conn, { t: "buzz", ms: Math.round(ms) });
    }
    return true;
  }

  // The name typed on the phone in `slot`, for its fighter's tag.
  function nameOf(slot) {
    const player = players[slot - FIRST_SLOT];
    return player ? player.name : "";
  }

  // The start card's Moves choice, "classic" or "ai", told to every phone
  // that has joined when it changes: a phone shows only the buttons these
  // moves have (pad.html).
  function setMoves(chosen) {
    const now = chosen === "ai" ? "ai" : "classic";
    if (now === moves) {
      return;
    }
    moves = now;
    players.forEach(function (player) {
      if (player) {
        send(player.conn, { t: "moves", moves: moves });
      }
    });
  }

  // The QR code for the link, as an SVG that grows to the box it is put in.
  function qrSvg(text) {
    if (typeof qrcode !== "function" || !text) {
      return "";
    }
    const code = qrcode(0, "M");
    code.addData(text);
    code.make();
    return code.createSvgTag({ cellSize: 8, margin: 2, scalable: true, alt: "QR code: " + text });
  }

  window.addEventListener("pagehide", function () {
    if (peer && !peer.destroyed) {
      peer.destroy();
    }
  });

  window.fightPhones = {
    start: start,
    records: records,
    rumble: rumble,
    nameOf: nameOf,
    setMoves: setMoves,
    qrSvg: qrSvg,
    watch: function (watch) {
      watchers.push(watch);
      watch(snapshot());
    }
  };
})();
