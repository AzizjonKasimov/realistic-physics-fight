#!/usr/bin/env python3
"""Plays the phone controller page (web/pad.html) in an iPhone simulator's
Safari with real touches, and says which of them zoom the page.

iPhone Safari ignores the page's "do not zoom" and has touch gestures no other
browser has, so only iOS itself shows whether the page stays at its size: a
desktop browser at an iPhone's size never zooms. This runs on a Mac, in
.github/workflows/iphone-check.yml, which tools/iphone_check.ps1 starts:

    python3 play.py --udid <simulator> --page before=<web folder> --page after=<web folder> --out <folder>

It serves each web folder, with stand_in.js in place of the page's link to the
game's screen, opens the page in the simulator's Safari, and touches it through
WebDriverAgent (Appium's, which must already run on port 8100): touches made by
Apple's own UI testing, so iOS takes them as a person's fingers. On the join
screen it types a name, taps, double-taps and pinches; on the controller it taps
one button and two buttons fast, holds a step while punching, slides a thumb off
its button, uses both thumbs at once, taps the gaps and the edges, pinches, and
mashes at random; held upright, sideways, and turned while playing; and some of it
on a slow phone, whose page answers iOS late (stand_in.js, ?busy). It also taps
and mashes a page with nobody there to take a tap, and one just loaded again in
the middle of fast taps.
After each it reads how far the page is zoomed (visualViewport.scale; 1 is the
page's own size), which buttons are still pressed though no finger is left, and
whether the gesture did what it is for: Join joins, a typed name is there.

Writes result.json, result.md and a picture of each zoomed page into --out.
Ends with 1 when the page named by --must-hold zoomed, a button of it stayed
pressed, or a gesture never did what it is for, tried three times.
"""
import argparse
import http.server
import json
import queue
import random
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import parse_qs, urlparse

HERE = Path(__file__).resolve().parent
PORT = 8123
DRIVER = "http://127.0.0.1:8100"
TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".png": "image/png"}
# How near to 1 a page still counts as at its own size.
CLOSE = 0.005


class Page:
    """One opening of the page: what it told, and what it is asked."""

    def __init__(self, number):
        self.number = number
        self.told = []
        self.asks = queue.Queue()
        self.zoomed = False  # and a case says so
        self.news = threading.Condition()
        self.asked = 0

    def hear(self, what):
        with self.news:
            self.told.append(what)
            self.news.notify_all()

    def wait(self, found, seconds, since=0):
        """The first told thing from `since` on for which found(it) holds, or None."""
        end = time.time() + seconds
        at = since
        with self.news:
            while True:
                while at < len(self.told):
                    if found(self.told[at]):
                        return self.told[at]
                    at += 1
                left = end - time.time()
                if left <= 0:
                    return None
                self.news.wait(left)

    def ask(self, code, seconds=20):
        """What the page's JavaScript makes of `code`."""
        self.asked += 1
        number = self.asked
        since = len(self.told)
        self.asks.put({"id": number, "code": code})
        told = self.wait(lambda it: it["kind"] == "answer" and it["id"] == number, seconds, since)
        if told is None:
            raise RuntimeError(f"The page did not answer: {code[:80]}")
        return told["result"]

    def said(self, kind, since=0):
        """What it told of one kind, in the order it happened there."""
        return sorted((it for it in self.told[since:] if it["kind"] == kind), key=lambda it: it["at"])

    def view(self):
        return self.said("view")[-1]


class Site:
    """Serves the pages, each web folder under its own name."""

    def __init__(self, folders):
        self.folders = folders
        self.pages = {}
        site = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *args):
                pass

            def reply(self, body, kind="application/json", status=200):
                self.send_response(status)
                self.send_header("Content-Type", kind)
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                try:
                    self.end_headers()
                    self.wfile.write(body)
                except ConnectionError:  # a page that has been left
                    self.close_connection = True

            def page(self):
                return site.pages.get(parse_qs(urlparse(self.path).query).get("page", [""])[0])

            def do_GET(self):
                path = urlparse(self.path).path
                if path == "/ask":
                    page, asked = self.page(), {}
                    if page:
                        try:
                            asked = page.asks.get(timeout=15)
                        except queue.Empty:
                            pass
                    return self.reply(json.dumps(asked).encode())
                parts = path.strip("/").split("/")
                folder = site.folders.get(parts[0])
                if folder and len(parts) == 2:
                    # The page as it is, but for its link to the big screen.
                    name = parts[1]
                    if name == "peerjs.min.js":
                        return self.reply((HERE / "stand_in.js").read_bytes(), TYPES[".js"])
                    if name == "relay.js":
                        return self.reply(b"", TYPES[".js"])
                    file = folder / name
                    if file.is_file():
                        return self.reply(file.read_bytes(), TYPES.get(file.suffix, "application/octet-stream"))
                self.reply(b"", "text/plain", 404)

            def do_POST(self):
                body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
                page = self.page()
                if page and urlparse(self.path).path == "/told":
                    for told in json.loads(body):
                        page.hear(told)
                self.reply(b"{}")

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
        self.server.daemon_threads = True
        threading.Thread(target=self.server.serve_forever, daemon=True).start()


def touch(at, x, y, down=45, to=None, hold=0):
    """One finger: down `at` ms from the start, up `down` ms later; with `to`, it
    first rests `hold` ms and then slides there, over the rest of the time."""
    steps = []
    if at:
        steps.append({"type": "pause", "duration": at})
    steps += [{"type": "pointerMove", "duration": 0, "x": x, "y": y}, {"type": "pointerDown", "button": 0}]
    if to:
        if hold:
            steps.append({"type": "pause", "duration": hold})
        steps.append({"type": "pointerMove", "duration": max(1, down - hold), "x": to[0], "y": to[1]})
    else:
        steps.append({"type": "pause", "duration": down})
    steps.append({"type": "pointerUp", "button": 0})
    return steps


class Phone:
    """The simulator, touched through WebDriverAgent."""

    def __init__(self, udid):
        self.udid = udid
        self.session = None

    def call(self, method, path, what=None, seconds=120):
        request = urllib.request.Request(DRIVER + path, method=method,
                                         data=None if what is None else json.dumps(what).encode(),
                                         headers={"Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=seconds) as answer:
                return json.loads(answer.read() or b"{}").get("value")
        except urllib.error.HTTPError as error:
            raise RuntimeError(f"{method} {path}: {error.code} {error.read()[:600].decode(errors='replace')}") from None
        except OSError as error:  # no answer in time
            raise RuntimeError(f"{method} {path}: {error}") from None

    def simctl(self, *args, **more):
        return subprocess.run(["xcrun", "simctl", *args], check=True, capture_output=True, text=True, **more).stdout

    def start(self):
        value = self.call("POST", "/session", {"capabilities": {"alwaysMatch": {}}})
        self.session = value["sessionId"]
        # Touch at once: do not wait for the page to fall quiet.
        self.call("POST", f"/session/{self.session}/appium/settings",
                  {"settings": {"waitForIdleTimeout": 0, "animationCoolOffTimeout": 0}})

    def touches(self, *fingers):
        self.call("POST", f"/session/{self.session}/actions", {"actions": [
            {"type": "pointer", "id": f"finger{number}", "parameters": {"pointerType": "touch"}, "actions": steps}
            for number, steps in enumerate(fingers)]})

    def turn(self, way):
        try:
            self.call("POST", f"/session/{self.session}/orientation",
                      {"orientation": "LANDSCAPE" if way == "sideways" else "PORTRAIT"})
        except RuntimeError as error:  # it looks before the phone has turned: the page tells when it has
            if "Rotate" not in str(error):
                raise

    def type(self, text):
        self.call("POST", f"/session/{self.session}/wda/keys", {"value": list(text)})

    def picture(self, file):
        file.parent.mkdir(parents=True, exist_ok=True)
        self.simctl("io", self.udid, "screenshot", str(file))


RECTS = """(function () {
  const found = {};
  document.querySelectorAll(".key, .bar, .hint, .halves, #name, #join-button, h1, p").forEach(function (box) {
    const at = box.getBoundingClientRect();
    if (at.width && at.height) {
      const name = box.id || box.dataset.button || box.className.split(" ")[0] || box.tagName.toLowerCase();
      found[name] = found[name] || [at.left, at.top, at.right, at.bottom];
    }
  });
  return found;
})()"""


# Leaves nobody there to take a tap: a copy of the page's main, which nothing
# listens to, in its place. iOS then zooms at every two quick taps, wherever
# there is something to zoom to. (To stop the clicks alone is not enough: iOS
# waits for the page's answer to each, and has mostly forgotten the two taps by
# then.)
NOBODY = "(function () { const main = document.querySelector('main'); main.replaceWith(main.cloneNode(true)); })()"


# The buttons that look pressed.
STUCK = "Array.from(document.querySelectorAll('.key.down')).map(function (key) { return key.dataset.button; })"


class Play:
    def __init__(self, site, phone, out):
        self.site, self.phone, self.out = site, phone, out
        self.page = None
        self.way = "upright"
        self.lies = {}   # how the phone is held -> where the page's corner lies on the screen
        self.rows = []
        self.notes = []
        self.count = 0

    # --- the page -------------------------------------------------------

    def open(self, version, **query):
        """A new page in place of the one before. When that one stands still, it
        comes in another tab of Safari's, and may lie elsewhere on the screen:
        held sideways, iOS 27 shows the tabs above it."""
        self.leave()
        self.count += 1
        page = Page(str(self.count))
        self.site.pages[page.number] = page
        url = f"http://localhost:{PORT}/{version}/pad.html?host=stand-in&page={page.number}"
        url += "".join(f"&{name}={value}" for name, value in query.items())
        for go in range(4):
            if self.page and go == 0:
                self.page.asks.put({"id": 0, "code": f"location.replace({json.dumps(url)})"})
            else:
                try:
                    self.phone.simctl("openurl", self.phone.udid, url)
                except subprocess.CalledProcessError:  # a phone just started may not take it yet
                    pass
            if page.wait(lambda it: it["kind"] == "view", 25 if self.page else 90):
                break
        else:
            raise RuntimeError(f"The page did not open: {url}")
        moved = bool(self.lies) and go > 0
        self.page, self.version = page, version
        if moved:
            self.lies = {}
            raise RuntimeError("the page came in another tab, and may lie elsewhere now")
        return page

    def leave(self):
        """Writes down a zoom of the page that no case saw: at the tap on Join
        before the first one, or later than a case looked."""
        if self.page and not self.page.zoomed:
            views = [it["scale"] for it in self.page.said("view")]
            far = max(views, key=lambda scale: abs(scale - 1))
            if abs(far - 1) > CLOSE:
                self.rows.append({"page": self.version, "held": self.way, "case": "between two cases", "before": views[0], "most": far,
                                  "ends": views[-1], "problem": "", "stuck": []})
                print(f"    ZOOMED   {self.version:7} {self.way:9} between two cases: {far}", flush=True)
                self.page.zoomed = True

    def turn(self, way):
        since = len(self.page.told)
        self.phone.turn(way)

        def turned(view):
            return view["kind"] == "view" and (view["inner"][0] > view["inner"][1]) == (way == "sideways")
        if not turned(self.page.view()) and not self.page.wait(turned, 15, since):
            raise RuntimeError(f"The phone did not turn {way}: {self.page.view()}")
        self.way = way
        time.sleep(1.0)

    def find_page(self, version):
        """Where the page lies on the screen, held this way: a tap tells."""
        page = self.open(version, listen=1)
        self.settled()
        for go in range(5):  # a phone just started may not hear the first
            # On the page wherever it lies, and above the name field.
            wide, high = page.view()["inner"]
            x, y = wide / 2, high / 2 - 20
            self.phone.touches(touch(0, x, y))
            told = page.wait(lambda it: it["kind"] == "event" and it["type"] == "pointerdown", 8)
            if told:
                break
        else:
            raise RuntimeError("A tap did not reach the page")
        self.lies[self.way] = (x - told["x"], y - told["y"])
        print(f"    {self.way}: the page is {page.view()['inner']} and lies at {self.lies[self.way]}", flush=True)

    def settled(self, still=0.5, seconds=15):
        """Waits until the page stands still and has heard every touch: a slow
        Mac brings it the last ones, and the keyboard, seconds late."""
        end, told = time.time() + seconds, None
        while time.time() < end:
            now = sum(it["kind"] != "answer" for it in list(self.page.told))
            if now == told:
                return
            told = now
            time.sleep(still)

    def at(self, x, y):
        """A place of the page on the phone's screen, where it shows now: not
        under the keyboard. Safari counts a place (getBoundingClientRect, a
        touch's clientX) from the corner of what shows of the page, not from the
        page's own: visualViewport's offsets are already in it, whether the open
        keyboard has pushed the page up or a zoom shows only a part of it
        (WebKit's LocalFrameView::documentToClientOffset)."""
        dx, dy = self.lies[self.way]
        seen = self.page.view()
        x, y = x * seen["scale"], y * seen["scale"]
        if not (0 <= x <= seen["width"] * seen["scale"] and 0 <= y <= seen["height"] * seen["scale"]):
            raise RuntimeError(f"that place does not show: {round(x)}, {round(y)} of {seen}")
        return x + dx, y + dy

    def corner(self, x, y):
        """A place of the page at its own size, on the phone's screen."""
        dx, dy = self.lies[self.way]
        return x + dx, y + dy

    def join(self, version, **query):
        """The page with its controller up, joined with a tap on Join."""
        page = self.open(version, **query)
        time.sleep(0.3)
        self.tap_join()
        return page

    def tap_join(self, tries=4):
        """Taps Join until the controller comes: a simulator on a busy Mac
        does not take every tap."""
        for go in range(1, tries + 1):
            if "join-button" in self.rects():
                self.phone.touches(touch(0, *self.middle("join-button")))
            try:
                return self.playing()
            except RuntimeError:
                if go == tries:
                    raise
                print(f"    Join took no tap ({go} of {tries})", flush=True)

    def playing(self, seconds=15):
        if not self.page.wait(lambda it: it["kind"] == "view" and it["playing"], seconds):
            raise RuntimeError("The controller did not come")
        time.sleep(0.4)

    def rects(self):
        return self.page.ask(RECTS)

    def middle(self, name):
        box = self.rects().get(name)
        if not box:
            raise RuntimeError(f"no {name} on the page now")
        return self.at((box[0] + box[2]) / 2, (box[1] + box[3]) / 2)

    # --- one case -------------------------------------------------------

    def case(self, name, gesture, presses=None):
        """Makes the gesture and writes down how far the page zoomed."""
        page = self.page
        since = len(page.told)
        before = page.view()["scale"]
        try:
            gesture()
            problem = ""
        except RuntimeError as error:
            problem = str(error)
        self.settled(0.8)
        stuck = self.page.ask(STUCK)
        if stuck:  # or has the page not heard the last finger yet?
            time.sleep(4)
            stuck = self.page.ask(STUCK)
        scales = [before] + [it["scale"] for it in self.page.said("view", since if self.page is page else 0)]
        far = max(scales, key=lambda scale: abs(scale - 1))
        row = {"page": self.version, "held": self.way, "case": name, "before": before, "most": far,
               "ends": self.page.view()["scale"], "problem": problem, "stuck": stuck}
        if presses is not None:
            # How many of the quick taps the page passed on as presses.
            held, downs = 0, 0
            for it in self.page.said("held", since):
                downs += bin(it["b"] & ~held).count("1")
                held = it["b"]
            row["presses"], row["taps"] = downs, presses
        zoomed = abs(far - 1) > CLOSE
        self.rows.append(row)
        mark = "ZOOMED" if zoomed else ("problem" if problem else "ok")
        print(f"    {mark:8} {self.version:7} {self.way:9} {name}: {before} -> {far}, ends {row['ends']}"
              + (f", {row['presses']} of {presses} presses" if presses is not None else "")
              + (f", STILL PRESSED: {', '.join(row['stuck'])}" if row["stuck"] else "")
              + (f" [{problem}]" if problem else ""), flush=True)
        if zoomed:
            self.page.zoomed = True
            file = self.out / "pictures" / f"{self.version}-{self.way}-{len(self.rows):03}.png"
            self.phone.picture(file)
            row["picture"] = file.name
        return row

    def reset(self, again):
        """A new page when the last case left this one zoomed, or pressed."""
        if abs(self.page.view()["scale"] - 1) > CLOSE or self.page.ask(STUCK):
            again()

    # --- the join screen ------------------------------------------------

    def join_screen(self, version):
        """Each gesture on a fresh join screen, then the controller that comes
        after it: a page zoomed here would still be zoomed there."""
        page = lambda: self.page  # noqa: E731

        def double(name, times=2, gap=130):
            def tap():
                x, y = self.middle(name)
                self.phone.touches(*[touch(at * gap, x, y) for at in range(times)])
            return tap

        def keyboard():
            for go in range(2):
                self.phone.touches(touch(0, *self.middle("name")))
                if page().wait(lambda it: it["kind"] == "view" and it["focus"] == "name", 5):
                    time.sleep(0.8)
                    return self.settled()
            raise RuntimeError("the name field took no tap")

        def name_typed():
            page().ask("document.getElementById('name').value = ''")
            keyboard()
            self.phone.type("Max")
            time.sleep(0.4)
            typed = page().ask("document.getElementById('name').value")
            self.phone.type("\n")
            self.playing()
            if typed.lower() != "max":
                raise RuntimeError(f"typed Max, and the field has {typed!r}")

        def typed_then_join():
            keyboard()
            self.phone.type("Max")
            self.settled()
            self.phone.touches(touch(0, *self.middle("join-button")))
            self.playing()

        def beside_the_field(then_join):
            def tap():
                keyboard()
                # Below the field, or above it where the keyboard leaves more room there.
                top, bottom = self.rects()["name"][1::2]
                end = page().view()["height"]
                room, y = end - bottom, (bottom + end) / 2
                if room <= 30 and top > room:
                    room, y = top, top / 2
                # Not at the very edge: held sideways, the camera is there, and no touch gets through.
                fingers = [touch(0, *self.at(page().view()["width"] / 5, y))]
                if then_join:
                    fingers.append(touch(220, *self.middle("join-button")))
                self.phone.touches(*fingers)
                self.settled()
                # The second tap may miss Join, which slides down as the keyboard
                # goes: it is there to see whether two taps zoom. And iOS brings a
                # tap to the field from up to 13 px away: held sideways, it can
                # have no more room than that.
                if not then_join and room > 30 and page().view()["focus"] == "name":
                    raise RuntimeError("the keyboard stayed")
            return tap

        def below():
            wide, high = page().view()["inner"]
            x, y = self.at(wide / 2, high - 30)
            self.phone.touches(touch(0, x, y), touch(130, x, y))

        def pinch():
            wide, high = page().view()["inner"]
            a, b = self.at(wide / 2 - 40, high * 0.3), self.at(wide / 2 + 40, high * 0.3)
            self.phone.touches(touch(0, *a, down=400, to=(a[0] - 100, a[1])), touch(0, *b, down=400, to=(b[0] + 100, b[1])))

        cases = [
            ("a name typed, then Enter", name_typed),
            ("double tap on the name field", double("name")),
            ("double tap on the title", double("h1")),
            ("double tap on the text", double("p")),
            ("double tap below everything", below),
            ("Join tapped 6 times fast while it connects", double("join-button", 6)),
            ("name field, then a tap beside it", beside_the_field(False)),
            ("pinch", pinch),
        ]
        if self.way == "upright":  # sideways the keyboard covers Join
            cases += [("a name typed, then Join above the keyboard", typed_then_join),
                      ("name field, a tap beside it and at once Join", beside_the_field(True))]

        def controller():
            if "join-button" in self.rects():
                if page().view()["focus"] != "name":
                    return self.tap_join()
                self.phone.type("\n")
            self.playing()

        for name, gesture in cases:
            for _ in range(3):  # a slow Mac at times loses a tap or a letter
                self.open(version, link=1200)
                time.sleep(0.3)
                if not any([self.case("join screen: " + name, gesture)["problem"],
                            self.case("then the controller, after " + name, controller)["problem"]]):
                    break

    def join_at_random(self, version, times):
        """Quick taps on the join screen, mostly on Join and at times beside it,
        at random: `times` fresh pages, each way the phone is held, half of them
        on a slow phone. Every touch on a page that zoomed goes into
        joins-<page>.txt."""
        for number in range(times):
            luck = random.Random(number)
            slow = number % 2 == 1
            page = self.open(version, link=luck.choice((100, 400, 1200)), listen=1, **({"busy": 150} if slow else {}))
            time.sleep(0.3)
            wide, high = page.view()["inner"]
            boxes = self.rects()
            fingers, at, told = [], 0, []
            for go in range(luck.randrange(2, 9)):
                name = luck.choices(("join-button", "h1", "p", "below", "name"), (70, 8, 8, 9, 5))[0]
                left, top, right, bottom = boxes.get(name) or (wide * 0.2, high * 0.85, wide * 0.8, high - 12)
                down = luck.randrange(25, 80)
                fingers.append(touch(at, *self.at(luck.uniform(left + 6, right - 6), luck.uniform(top + 4, bottom - 4)), down=down))
                told.append(f"{name}@{at}")
                at += down + luck.choice((15, 30, 50, 80, 120, 200, 330, 480))
            since = len(page.told)
            row = self.case(f"join screen{', a slow phone' if slow else ''}, random taps {number + 1}: {' '.join(told)}",
                            lambda: self.phone.touches(*fingers))
            time.sleep(0.6)
            row["most"] = max([row["most"], page.view()["scale"]], key=lambda scale: abs(scale - 1))
            if abs(row["most"] - 1) > CLOSE:
                page.zoomed = True
                lines = [f"== {version}, {self.way}, {row['case']}: {row['most']}"]
                lines += [f"{it['at']:7} {it['kind']:6} " + " ".join(f"{key}={value}" for key, value in it.items() if key not in ("kind", "at", "inner"))
                          for it in sorted((it for it in page.told[since:] if it["kind"] in ("event", "heard", "view")), key=lambda it: it["at"])]
                with (self.out / f"joins-{version}.txt").open("a", encoding="utf-8") as file:
                    file.write("\n".join(lines) + "\n")

    # --- the controller -------------------------------------------------

    def controller(self, version, held="", seeds=3, few=False, **query):
        """Every gesture on the controller, as the phone is held now, or a few."""
        def fresh():
            self.join(version, **query)

        if query or not self.page.view()["playing"] or self.version != version:
            fresh()
        box = self.rects()
        wide, high = self.page.view()["inner"]

        def key(name, dx=0.5, dy=0.5):
            left, top, right, bottom = box[name]
            return self.corner(left + (right - left) * dx, top + (bottom - top) * dy)

        jab, cross, step, back = key("jab"), key("cross"), key("in"), key("back")
        first, second = box["halves"][:2], box["halves"][2:]
        if self.way == "sideways":
            gap = self.corner((max(box["in"][2], box["back"][2]) + box["jab"][0]) / 2, (first[1] + second[1]) / 2)
        else:
            gap = self.corner((first[0] + second[0]) / 2, (box["in"][3] + box["jab"][1]) / 2)
        bar = self.corner(wide / 2, (box["bar"][1] + box["bar"][3]) / 2)
        left, right = self.corner(4, high / 2), self.corner(wide - 4, high / 2)
        top, bottom = self.corner(wide / 2, 4), self.corner(wide / 2, high - 4)
        send = self.phone.touches

        def run(name, *fingers, presses=None):
            self.reset(fresh)
            self.case(held + name, lambda: send(*fingers), presses)

        run("12 fast jabs", *[touch(at * 110, *jab) for at in range(12)], presses=12)
        run("16 very fast jabs", *[touch(at * 70, *jab, down=30) for at in range(16)], presses=16)
        run("jab and cross by turns, fast", *[touch(at * 90, *(cross if at % 2 else jab), down=40) for at in range(14)], presses=14)
        run("jab and cross by turns, two fingers overlapping",
            *[touch(at * 80, *(cross if at % 2 else jab), down=110) for at in range(12)])
        run("step held, 12 fast jabs", touch(0, *step, down=1600), *[touch(200 + at * 110, *jab) for at in range(12)])
        run("step held, jab and cross by turns", touch(0, *step, down=1600),
            *[touch(200 + at * 95, *(cross if at % 2 else jab)) for at in range(13)])
        run("step held, its thumb slides over to back, 8 fast jabs", touch(0, *step, down=1300, to=back, hold=300),
            *[touch(200 + at * 110, *jab) for at in range(8)])
        run("both thumbs at once, 8 times", *[touch(at * 150, *place, down=60) for at in range(8) for place in (step, jab)])
        if few:
            run("double tap on the top bar", touch(0, *bar), touch(130, *bar))
            run("pinch from edge to edge", touch(0, *left, down=500, to=(left[0] + 60, left[1])),
                touch(0, *right, down=500, to=(right[0] - 60, right[1])))
            run("mash 1: two thumbs at random for 7 s", *self.mash(0, box, wide, high))
            return
        run("both thumbs held, sliding apart", touch(0, *step, down=500, to=(step[0] - 40, step[1] - 60), hold=60),
            touch(0, *jab, down=500, to=(jab[0] + 40, jab[1] + 60), hold=60))
        run("both thumbs held, sliding together", touch(0, *step, down=500, to=((step[0] + gap[0]) / 2, step[1]), hold=60),
            touch(0, *cross, down=500, to=((cross[0] + gap[0]) / 2, cross[1]), hold=60))
        run("second thumb lands late, both slide apart", touch(0, *back, down=900, to=(back[0] - 30, back[1] + 50), hold=300),
            touch(250, *cross, down=650, to=(cross[0] + 30, cross[1] - 50), hold=60))
        run("tap, then tap and hold", touch(0, *jab), touch(120, *jab, down=900))
        run("tap, then tap and slide", touch(0, *jab), touch(120, *jab, down=600, to=(jab[0], jab[1] - 90), hold=60))
        run("double tap with two fingers", *[touch(at, *place) for at in (0, 130) for place in (jab, cross)])
        for name, place in [("the gap between the halves", gap), ("the top bar", bar), ("the left edge", left),
                            ("the right edge", right), ("the top edge", top), ("the bottom edge", bottom)]:
            run(f"double tap on {name}", touch(0, *place), touch(130, *place))
        run("pinch from the gap", touch(0, gap[0] - 4, gap[1], down=400, to=(gap[0] - 110, gap[1])),
            touch(0, gap[0] + 4, gap[1], down=400, to=(gap[0] + 110, gap[1])))
        run("pinch from edge to edge", touch(0, *left, down=500, to=(left[0] + 60, left[1])),
            touch(0, *right, down=500, to=(right[0] - 60, right[1])))
        run("edge held, fast jabs", touch(0, *left, down=1500), *[touch(150 + at * 110, *jab) for at in range(11)])
        for seed in range(seeds):
            run(f"mash {seed + 1}: two thumbs at random for 7 s", *self.mash(seed, box, wide, high))
        self.phone.picture(self.out / "pictures" / f"{version}-{self.way}-controller.png")

    def mash(self, seed, box, wide, high):
        """Two thumbs, each on its own half, mostly on the buttons and at times
        beside them: taps, holds, and slides, as in a real fight."""
        luck = random.Random(seed)
        fingers = []
        for half in ("in", "back"), ("jab", "cross"):
            at = luck.randrange(0, 200)
            while at < 7000:
                left, top, right, bottom = box[luck.choice(half)]
                if luck.random() < 0.15:
                    x, y = luck.uniform(3, wide - 3), luck.uniform(3, high - 3)
                else:
                    x, y = luck.uniform(left + 4, right - 4), luck.uniform(top + 4, bottom - 4)
                kind = luck.random()
                down = luck.randrange(30, 90) if kind < 0.75 else luck.randrange(150, 700)
                to = None
                if kind > 0.9:
                    to = (min(wide - 2, max(2, x + luck.uniform(-60, 60))), min(high - 2, max(2, y + luck.uniform(-60, 60))))
                    to = self.corner(*to)
                fingers.append(touch(at, *self.corner(x, y), down=down, to=to))
                at += down + luck.randrange(30, 140)
        return fingers

    def taken_by_nobody(self, version):
        """Quick taps and mashing on a page with nobody there to take a tap, as
        iOS finds it now and then in a real fight: it zooms to the box under the
        finger, by as much as makes that box fill the screen. A page that stays
        at its size here has nothing to zoom to."""
        def quickly(place):
            return lambda: self.phone.touches(*[touch(at * 110, *place) for at in range(6)])

        for name in ("join-button", "name", "h1", "p", "below"):
            page = self.open(version)
            time.sleep(0.3)
            page.ask(NOBODY)
            wide, high = page.view()["inner"]
            self.case(f"join screen, nobody there: 6 fast taps on {name}",
                      quickly(self.at(wide / 2, high - 30) if name == "below" else self.middle(name)))

        def fresh():
            self.join(version)
            self.page.ask(NOBODY)
        fresh()
        box = self.rects()
        wide, high = self.page.view()["inner"]
        for name in ("bar", "in", "jab"):
            self.reset(fresh)
            self.case(f"the controller, nobody there: 6 fast taps on {name}", quickly(self.middle(name)))
        for seed in range(2):
            self.reset(fresh)
            fingers = self.mash(seed, box, wide, high)
            self.case(f"the controller, nobody there: mash {seed + 1}", lambda: self.phone.touches(*fingers))

    def loaded_again(self, version, times=9):
        """Fast taps, then the page loaded again on a slow phone and tapped
        twice at once: iOS may keep the last tap of the page before, and bring
        it to the new page with its first touch."""
        for go in range(times):
            if go % 3 == 2:
                self.open(version)
                time.sleep(0.3)
                before, place = "two taps on the name field", self.middle("name")
                self.phone.touches(touch(0, *place), touch(130, *place))
            else:
                self.join(version)
                before, place = "fast jabs", self.middle("jab")
                self.phone.touches(*[touch(at * 70, *place, down=30) for at in range(6)])
            self.open(version, link=1200, busy=150)
            time.sleep(0.3)
            name = ("join-button", "h1", "h1", "name")[go % 4]
            place = self.middle(name)
            self.case(f"{before}, the page loaded again, double tap on {name} ({go + 1})",
                      lambda: self.phone.touches(touch(0, *place), touch(80, *place)))

    def zoomed_all_the_same(self, version):
        """The page zoomed by its viewport line, as no tap can: does the
        controller then still show whole, and does it still work?"""
        self.join(version).zoomed = True  # on purpose: no case of its own
        since = len(self.page.told)
        self.page.ask("document.querySelector('meta[name=viewport]').setAttribute('content', 'width=device-width, initial-scale=1.3, viewport-fit=cover')")
        time.sleep(1.5)
        self.phone.picture(self.out / "pictures" / f"{version}-zoomed-all-the-same.png")
        # The buttons and what shows of the page, read at one moment: what the
        # page told last may be from the middle of the zoom.
        boxes, scale, wide, high = self.page.ask(
            f"(function () {{ const seen = window.visualViewport; return [{RECTS}, seen.scale, seen.width, seen.height]; }})()")
        whole = all(left > -1 and top > -1 and right < wide + 1 and bottom < high + 1  # from the corner of what shows: at()
                    for left, top, right, bottom in boxes.values())
        zoomed = [it["scale"] for it in self.page.said("view", since)]
        since = len(self.page.told)
        left, top, right, bottom = boxes["jab"]
        self.phone.touches(touch(0, *self.corner((left + right) / 2 * scale, (top + bottom) / 2 * scale), down=80))
        time.sleep(0.6)
        works = [it["b"] for it in self.page.said("held", since)] == [4, 0]
        said = (f"{version}: a viewport line of 1.3 zoomed it to {round(scale, 3)} (by way of {zoomed}), and the controller "
                f"{'shows' if whole else 'does not show'} whole, and {'works' if works else 'does not work'}")
        print("    " + said, flush=True)
        self.notes.append(said)

    def events(self, version):
        """Every touch and pointer event the page gets, for a few gestures with
        both thumbs, into events-<page>.txt: to see why a press is lost or
        doubled."""
        self.join(version, listen=1)
        box = self.rects()
        wide, high = self.page.view()["inner"]

        def key(name):
            left, top, right, bottom = box[name]
            return self.corner((left + right) / 2, (top + bottom) / 2)
        step, jab, cross = key("in"), key("jab"), key("cross")
        lines = []
        for name, fingers in [
            ("step held, 3 fast jabs", [touch(0, *step, down=700)] + [touch(200 + at * 110, *jab) for at in range(3)]),
            ("jab and cross by turns, overlapping", [touch(at * 80, *(cross if at % 2 else jab), down=110) for at in range(6)]),
            ("mash 1", self.mash(0, box, wide, high)), ("mash 2", self.mash(1, box, wide, high)),
            ("mash 3", self.mash(2, box, wide, high)),
        ]:
            since = len(self.page.told)
            self.phone.touches(*fingers)
            self.settled(1.0)
            lines.append(f"== {name}: {len(fingers)} touches asked for; still pressed at the end: {self.page.ask(STUCK)}")
            for it in sorted((it for it in self.page.told[since:] if it["kind"] in ("event", "held")), key=lambda it: it["at"]):
                lines.append(f"{it['at']:7} " + (f"        held {it['b']}" if it["kind"] == "held"
                                                 else f"{it['type']:18} {it['ids']} {it['on']} {it['x']:.0f},{it['y']:.0f}"))
        (self.out / f"events-{version}-{self.way}.txt").write_text("\n".join(lines) + "\n")
        print(f"    {version}, {self.way}: " + "; ".join(line[3:] for line in lines if line.startswith("==")), flush=True)

    # --- everything -----------------------------------------------------

    def find_both(self, version):
        self.open(version)
        for way in ("upright", "sideways"):
            self.turn(way)
            self.find_page(version)

    def part(self, way, what, version, *args, tries=3, **more):
        """One part of the play, with the phone held this way. A Mac at times
        stands still for a while: the part is then played again from its start,
        and what it wrote down until then stays. So it is when the page does not
        lie where it did at the start: the touches may have missed."""
        for go in range(1, tries + 1):
            try:
                if go > 1 or len(self.lies) < 2:
                    self.find_both(version)
                self.turn(way)
                self.open(version)
                what(version, *args, **more)
                x, y = self.lies[self.way]
                self.find_page(version)
                if max(abs(self.lies[self.way][0] - x), abs(self.lies[self.way][1] - y)) > 1:
                    raise RuntimeError(f"the page lay at {x}, {y} at the start")
                return
            except RuntimeError as error:
                print(f"    STOPPED ({go} of {tries}): {error}", flush=True)
                if go == tries:
                    raise

    def turned_while_playing(self, version):
        self.join(version)
        self.case("turned sideways while playing", lambda: self.turn("sideways"))
        self.controller(version, "after the turn: ", few=True)

    def everything(self, versions, seeds):
        for version in versions:
            for way in ("upright", "sideways"):
                print(f"==> {version}, {way}", flush=True)
                self.part(way, self.join_screen, version)
                self.part(way, self.join_at_random, version, 20)
                self.part(way, self.controller, version, seeds=seeds)
                self.part(way, self.controller, version, "a slow phone: ", few=True, busy=150)
                self.part(way, self.taken_by_nobody, version)
                self.part(way, self.loaded_again, version)
            self.part("upright", self.turned_while_playing, version)
            self.part("upright", self.zoomed_all_the_same, version)
            self.part("sideways", self.events, version)


def never_worked(rows):
    """The cases that had a problem every time they were played: (page, held, case)."""
    tries = {}
    for row in rows:
        tries.setdefault((row["page"], row["held"], row["case"]), []).append(row["problem"])
    return [case for case, problems in tries.items() if all(problems)]


def table(rows):
    """The cases as a table, a column for each page."""
    pages = list(dict.fromkeys(row["page"] for row in rows))
    lines = ["| Held | What the fingers did | " + " | ".join(pages) + " |", "| --- | --- |" + " --- |" * len(pages)]
    seen, never = {}, never_worked(rows)
    for row in rows:
        found = seen.setdefault((row["held"], row["case"]), {})
        # Of a case played again, the worst.
        found[row["page"]] = max(found.get(row["page"], row), row, key=lambda it: (abs(it["most"] - 1), len(it["stuck"]), it["problem"]))
    for (held, case), found in seen.items():
        cells = []
        for page in pages:
            row = found.get(page)
            if not row:
                cells.append("")
                continue
            text = f"**{row['most']}**" if abs(row["most"] - 1) > CLOSE else "1"
            if abs(row["ends"] - row["most"]) > CLOSE:
                text += f", ends {row['ends']}"
            if "presses" in row:
                text += f" ({row['presses']} of {row['taps']} presses)"
            if row["stuck"]:
                text += f", {' and '.join(row['stuck'])} still pressed"
            if row["problem"]:
                text += f" **[{row['problem']}]**" if (page, held, case) in never else f" [once: {row['problem']}]"
            cells.append(text)
        lines.append(f"| {held} | {case} | " + " | ".join(cells) + " |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--udid", required=True)
    parser.add_argument("--page", action="append", required=True, help="name=web folder")
    parser.add_argument("--must-hold", default="", help="the page that must never zoom, keep no button pressed, and do what each gesture is for")
    parser.add_argument("--seeds", type=int, default=3, help="random mashes, each way the phone is held")
    parser.add_argument("--events", action="store_true", help="only write every event the page gets, for a few gestures")
    parser.add_argument("--joins", type=int, default=0, help="only tap the join screen fast at random, on so many pages each way, and play a slow phone")
    parser.add_argument("--out", type=Path, required=True)
    options = parser.parse_args()
    folders = {}
    for item in options.page:
        name, _, folder = item.partition("=")
        folders[name] = Path(folder).resolve()
    options.out.mkdir(parents=True, exist_ok=True)
    phone = Phone(options.udid)
    play = Play(Site(folders), phone, options.out)
    failed = ""
    try:
        play.open(next(iter(folders)))
        phone.start()
        print("==> " + play.page.ask("navigator.userAgent"), flush=True)
        if options.events:
            for name in folders:
                play.part("sideways", play.events, name)
        elif options.joins:
            for way in ("upright", "sideways"):
                for name in folders:
                    print(f"==> {name}, {way}", flush=True)
                    play.part(way, play.join_at_random, name, options.joins)
                    play.part(way, play.controller, name, "a slow phone: ", few=True, busy=150)
        else:
            play.everything(list(folders), options.seeds)
    except Exception as error:  # what was played until then is still told
        failed = f"{type(error).__name__}: {error}"
        try:
            phone.picture(options.out / "pictures" / "stopped-here.png")
        except Exception:
            pass
    (options.out / "result.json").write_text(json.dumps(play.rows, indent=1))
    zoomed = [row for row in play.rows if abs(row["most"] - 1) > CLOSE]
    text = table(play.rows) if play.rows else ""
    text += "".join(f"\n{note}.\n" for note in play.notes)
    if failed:
        text += f"\nStopped early: {failed}\n"
    (options.out / "result.md").write_text(text)
    print(text)
    stuck = [row for row in play.rows if row["stuck"]]
    never = never_worked(play.rows)
    for name in folders:
        print(f"{name}: zoomed in {sum(row['page'] == name for row in zoomed)} of {sum(row['page'] == name for row in play.rows)} cases, "
              f"a button stayed pressed in {sum(row['page'] == name for row in stuck)}, "
              f"and {sum(page == name for page, *_ in never)} never did what they are for"
              + "".join(f"; {held}: {case}" for page, held, case in never if page == name))
    held = options.must_hold not in [row["page"] for row in zoomed + stuck] + [page for page, *_ in never]
    sys.exit(0 if held and not failed else 1)


if __name__ == "__main__":
    main()
