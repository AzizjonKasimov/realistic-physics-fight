// Stands in for the game's screen while tools/iphone/play.py plays the phone
// controller page (web/pad.html) in an iPhone simulator. play.py serves it in
// place of the page's peerjs.min.js and relay.js, so the page itself runs as
// it is, and the link to the big screen opens at once and takes the phone as
// the left fighter.
//
// It also is play.py's eye and hand in the page: it says how far the page is
// zoomed whenever that changes, which buttons the page told the screen are
// held, and answers what play.py asks. It listens to no touch, so that iOS
// treats the page's touches as it does without it, but on a page opened with
// ?listen, where play.py finds out where on the phone's screen the page lies.
//
// With ?busy=<ms> it plays a slow phone: the page's thread is busy in bursts of
// up to so many ms, so iOS hears late what became of each touch and each tap.
(function () {
  "use strict";

  const query = new URLSearchParams(location.search);
  const page = query.get("page");
  const linkMs = Number(query.get("link") || 100);
  const busyMs = Number(query.get("busy") || 0);

  // What there is to tell goes in bundles: a message for each touch event would
  // keep the page busy.
  let untold = [];
  function send(more) {
    if (untold.length) {
      const body = JSON.stringify(untold);
      untold = [];
      fetch("/told?page=" + page, Object.assign({ method: "POST", body: body }, more)).catch(function () {});
    }
  }
  function tell(kind, what) {
    untold.push(Object.assign({ kind: kind, at: Math.round(performance.now()) }, what));
    if (untold.length === 1) {
      setTimeout(send, 40);
    }
  }
  window.addEventListener("pagehide", function () { send({ keepalive: true }); });

  function view() {
    const seen = window.visualViewport;
    function tenth(value) { return Math.round(value * 10) / 10; }
    return {
      scale: Math.round(seen.scale * 1000) / 1000,
      left: tenth(seen.offsetLeft),
      top: tenth(seen.offsetTop),
      width: tenth(seen.width),
      height: tenth(seen.height),
      inner: [innerWidth, innerHeight],
      playing: document.documentElement.classList.contains("playing"),
      focus: document.activeElement ? document.activeElement.id : "",
    };
  }
  if (busyMs) {
    (function burst() {
      const end = performance.now() + busyMs * (0.5 + Math.random() / 2);
      while (performance.now() < end) { /* busy */ }
      setTimeout(burst, 10);
    })();
  }

  let last = "";
  setInterval(function () {
    const now = view();
    const text = JSON.stringify(now);
    if (text !== last) {
      last = text;
      tell("view", now);
    }
  }, 30);

  async function answer() {
    for (;;) {
      try {
        const asked = await (await fetch("/ask?page=" + page)).json();
        if (asked.code) {
          let result = null;
          try {
            result = await new Function("return (" + asked.code + ")")();
          } catch (error) {
            result = { error: String(error) };
          }
          tell("answer", { id: asked.id, result: result === undefined ? null : result });
          send();
        }
      } catch (error) {
        await new Promise(function (done) { setTimeout(done, 200); });
      }
    }
  }
  answer();

  if (query.has("listen")) {
    // What became of each touch once the page has heard it.
    const joinButton = document.getElementById("join-button");
    ["touchstart", "touchend"].forEach(function (type) {
      window.addEventListener(type, function (event) {
        tell("heard", {
          type: type,
          stamp: Math.round(event.timeStamp),
          cancelable: event.cancelable,
          prevented: event.defaultPrevented,
          on: event.target.id || event.target.nodeName,
          joinOff: joinButton.disabled,
        });
      }, { passive: true });
    });
    ["pointerdown", "pointerup", "pointercancel", "lostpointercapture", "touchstart", "touchend", "touchcancel", "click"].forEach(function (type) {
      window.addEventListener(type, function (event) {
        const touches = event.changedTouches ? Array.from(event.changedTouches) : [event];
        // Main takes the touches on the buttons (pad.html), so the place tells.
        const on = Array.from(document.querySelectorAll(".key")).find(function (key) {
          const box = key.getBoundingClientRect();
          return touches[0].clientX > box.left && touches[0].clientX < box.right && touches[0].clientY > box.top && touches[0].clientY < box.bottom;
        }) || (event.target.closest && event.target.closest("[id]"));
        tell("event", {
          type: type,
          ids: touches.map(function (touch) { return touch.identifier === undefined ? touch.pointerId : touch.identifier; }),
          x: touches[0].clientX,
          y: touches[0].clientY,
          on: on ? on.dataset.button || on.id : event.target.nodeName,
        });
      }, { capture: true, passive: true });
    });
  }

  // PeerJS and relay.js, as far as pad.html uses them.
  function Heard() {
    const heard = {};
    return {
      on: function (type, call) { (heard[type] = heard[type] || []).push(call); },
      fire: function (type, what) { (heard[type] || []).forEach(function (call) { call(what); }); },
    };
  }
  window.Peer = function () {
    const peer = Heard();
    const conn = Heard();
    conn.open = false;
    conn.peerConnection = {};
    conn.send = function (message) {
      if (message.t === "join") {
        setTimeout(function () {
          conn.fire("data", { t: "hello", side: "left", name: message.name });
        }, 20);
      } else if (message.t === "s" && message.b !== conn.held) {
        conn.held = message.b;
        tell("held", { b: message.b });
      }
    };
    setTimeout(function () { peer.fire("open"); }, 20);
    return {
      destroyed: false,
      on: peer.on,
      connect: function () {
        setTimeout(function () { conn.open = true; conn.fire("open"); }, linkMs);
        return conn;
      },
      destroy: function () { this.destroyed = true; conn.open = false; },
    };
  };
  window.fightRelay = { config: function () { return Promise.resolve({ config: {}, relay: false }); } };
})();
