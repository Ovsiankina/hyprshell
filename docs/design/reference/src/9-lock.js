/* ── lock: the sheet closes over the desktop. The slate menu at full size: a wide swirl column,
 everything you use hangs off its right side. The paint answers your typing, the controls do not move. ── */
var LOCKFIELD = ["....\\.o.o\\..o", ".....oo/..o.o", "....o/o/.....", "o.\\./...o....", "...o.o......."];
var mmss = function (s) {
  s = Math.max(0, Math.round(s));
  return Math.floor(s / 60) + ":" + ("0" + (s % 60)).slice(-2);
};
/* name, load, battery or load, reading, second line */
var LOCKINFO = {
  cpu: [
    function (V) {
      return V.cpu;
    },
    "load",
    function (V) {
      return pct(V.cpu);
    },
    function (V) {
      return Math.round(V.ct) + " °C, " + V.ghz.toFixed(1) + " GHz";
    },
  ],
  gpu: [
    function (V) {
      return V.gpu;
    },
    "load",
    function (V) {
      return pct(V.gpu);
    },
    function (V) {
      return Math.round(V.gt) + " °C, " + Math.round(V.watt) + " W";
    },
  ],
  mem: [
    function (V) {
      return V.mem / (V.memt || 32);
    },
    "load",
    function (V) {
      return V.mem.toFixed(1) + " GB";
    },
    function (V) {
      return "of " + (V.memt || 32) + " GB";
    },
  ],
  temp: [
    function (V) {
      return V.ct / 100;
    },
    "load",
    function (V) {
      return Math.round(V.ct) + " °C";
    },
    function (V) {
      return V.top + " uses " + V.topPct + "%";
    },
  ],
  bat: [
    function (V) {
      return V.batt;
    },
    "battery",
    function (V) {
      return pct(V.batt);
    },
    function (V) {
      return V.left + " left";
    },
  ],
};
/* stands in for PAM in the previews: four letters or more open it, the third miss makes you wait. Nothing is kept. */
function demoCheck() {
  var left = 3;
  return function (text, done) {
    setTimeout(function () {
      if (text.length >= 4) {
        left = 3;
        return done({ ok: true });
      }
      left--;
      if (left) return done({ left: left });
      left = 3;
      done({ wait: 20 });
    }, 700);
  };
}
/* the ground comes in as dots: small, even, close together, like the digits of the clock. They grow diagonal by diagonal
 from the bottom left corner to the top right one, stand as dots for a moment, then melt into one flat sheet. */
var DOTIN = { across: 400, grow: 240, pitch: 1 / 72 };
function dotsIn(cv, root) {
  var W = root.offsetWidth,
    H = root.offsetHeight,
    q = Math.min(2, window.devicePixelRatio || 1),
    k = speed(),
    x = cv.getContext("2d"),
    P = H * DOTIN.pitch,
    nx = Math.ceil(W / P),
    ny = Math.ceil(H / P),
    last = nx + ny - 2,
    from = 0,
    t0 = performance.now(),
    id = 0,
    dead = false;
  function full() {
    if (dead) return;
    stop();
    cv.classList.add("full");
    cv.width = cv.height = 1;
  }
  function stop() {
    dead = true;
    cancelAnimationFrame(id);
    clearTimeout(to);
  }
  var to = setTimeout(full, RM.matches ? 0 : (DOTIN.across + DOTIN.grow) * k + 50);
  if (RM.matches) {
    full();
    return stop;
  }
  cv.classList.remove("full");
  cv.width = W * q;
  cv.height = H * q;
  x.scale(q, q);
  x.fillStyle = getComputedStyle(cv).getPropertyValue("--ground");
  /* a dot only ever grows, so nothing has to be cleared, and finished diagonals are not drawn again */
  (function step() {
    if (dead) return;
    var t = (performance.now() - t0) / k;
    x.beginPath();
    for (var s = from; s <= last; s++) {
      var a = (t - (DOTIN.across * s) / last) / DOTIN.grow;
      if (a <= 0) break;
      if (a >= 1) {
        a = 1;
        if (s === from) from++;
      }
      var r =
        P *
        (a < 0.3
          ? 0.41 * (1 - Math.pow(1 - a / 0.3, 2))
          : a < 0.62
            ? 0.41
            : 0.41 + 0.32 * Math.pow((a - 0.62) / 0.38, 1.6));
      for (var i = Math.max(0, s - ny + 1); i <= Math.min(s, nx - 1); i++) {
        var cx = (i + 0.5) * P,
          cy = H - (s - i + 0.5) * P;
        x.moveTo(cx + r, cy);
        x.arc(cx, cy, r, 0, 6.2832);
      }
    }
    x.fill();
    if (from > last) full();
    else id = requestAnimationFrame(step);
  })();
  return stop;
}
function lock(host, o) {
  o = Object.assign(
    {
      root: host,
      uptime: "",
      media: null,
      show: ["cpu", "gpu", "mem", "bat"],
      field: true,
      mode: true,
      check: demoCheck(),
    },
    o,
  );
  host.classList.add("hs-lock");
  host.hidden = true;
  host.setAttribute("role", "dialog");
  host.setAttribute("aria-label", "locked");
  var V = o.vitals,
    col = el("div", "hs-lock-col"),
    a = el("canvas"),
    t = el("div", "hs-lock-n", '<span class="hs-title">locked</span>'),
    b = el("canvas"),
    f = el("div", "hs-lock-f"),
    top = el("div", "hs-lock-top"),
    date = el(
      "div",
      "hs-lock-date hs-unit",
      '<span class="hs-title"></span><span class="hs-option hs-2">' +
        (o.uptime ? "up " + esc(o.uptime) : "") +
        "</span>",
    ),
    num = el("div", "hs-unit"),
    info = el("div", "hs-lock-info"),
    right = el("div", "hs-lock-right"),
    m = mark("emblem", 232);
  col.append(a, t, b);
  top.append(date, num);
  if (V) top.append(info);
  dots(f, LOCKFIELD, { pitch: 40 });
  m.classList.add("hs-fixture");
  var gr = el("canvas", "hs-lock-g"),
    halt = null;
  host.append(gr, f, top, right, col);
  if (o.field) host.append(m);
  var so = { screen: o.root, panel: col, eye: [0.56, 0.6], seed: 52 },
    S = [swirl(a, so), swirl(b, so)],
    typed = [],
    held = false,
    busy = 0,
    asked = 0,
    until = 0,
    cells = [];
  cut(a, "slash", "down");
  cut(b, "two", "up");
  function surge(n) {
    S.forEach(function (s) {
      s.surge(n);
    });
  }
  function sensors(w) {
    var cols = Math.floor((w - 24 * (o.show.length - 1)) / o.show.length / 6);
    if (info._c !== cols) {
      info._c = cols;
      info.innerHTML = "";
      info.style.gridTemplateColumns = "repeat(" + o.show.length + "," + cols * 6 + "px)";
      cells = o.show.map(function (k) {
        var I = LOCKINFO[k],
          c = el(
            "div",
            "hs-lock-cell hs-unit",
            '<div class="hs-option"><span>' + k + "</span><b></b></div>",
          ),
          cv = el("canvas"),
          l = el("div", "hs-small");
        c.append(cv, l);
        info.append(c);
        trace(cv, {
          mode: I[1],
          cols: cols,
          rows: 7,
          pitch: 6,
          value: function () {
            return I[0](V);
          },
        });
        return { I: I, c: c, v: c.querySelector("b"), l: l };
      });
    }
    cells.forEach(function (x) {
      x.v.textContent = x.I[2](V);
      x.l.textContent = x.I[3](V);
      x.c.dataset.level = levelOf(x.I[1], x.I[0](V));
    });
  }
  function tick() {
    var d = new Date(),
      W = o.root.offsetWidth,
      H = o.root.offsetHeight;
    if (!W) return;
    host.style.setProperty("--lx", Math.round(W * 0.09) + "px");
    host.style.setProperty("--lw", Math.round(W * 0.34) + "px");
    var p = Math.floor(Math.min(H * 0.026, (W * 0.57 - 140) / 33)),
      s = ("0" + d.getHours()).slice(-2) + ":" + ("0" + d.getMinutes()).slice(-2);
    if (num._p !== p) {
      num._p = p;
      num._t = null;
    }
    digits(num, s, { pitch: p, color: "ink" });
    num.setAttribute("aria-label", s);
    num.setAttribute("role", "img");
    date.firstChild.textContent = DAY[d.getDay()] + " " + d.getDate() + " " + MON[d.getMonth()];
    if (V) sensors(33 * p - 5);
    if (until) {
      var w = Math.ceil((until - Date.now()) / 1000);
      if (w <= 0) {
        until = 0;
        say("");
        state();
      } else say("too many tries. again in " + mmss(w), true);
    }
  }
  setInterval(function () {
    if (isOpen(host)) tick();
  }, 1000);
  if (window.ResizeObserver) new ResizeObserver(tick).observe(o.root);
  var cap = el("div", "hs-lock-cap"),
    warn = el("span", "hs-caption"),
    caps = el("span", "hs-caption", "caps lock is on"),
    inp = el("input", "hs-in"),
    shp = el("div", "hs-lock-shapes"),
    car = el("i", "hs-lock-caret"),
    fld = el("form", "hs-lock-field hs-unit"),
    msg = "",
    SP = 48;
  shp.append(el("div"));
  shp.setAttribute("aria-hidden", "true");
  /* a caption is a tab above the plate, so nothing below it moves */
  function say(x, same) {
    if (msg === x) return;
    msg = x;
    warn.textContent = x;
    warn.hidden = !x;
    warn.setAttribute("role", same ? "timer" : "alert");
  }
  warn.hidden = caps.hidden = true;
  function state() {
    inp.placeholder = held ? "" : until ? "wait" : "password";
    inp.readOnly = !!until;
    var n = typed.length,
      max = Math.max(4, Math.floor((shp.offsetWidth - 6) / SP) || 13);
    shp.firstChild.style.transform = n > max ? "translateX(" + (max - n) * SP + "px)" : "";
    car.style.transform = "translateX(" + (n && !held ? Math.min(n, max) * SP + 1 : 0) + "px)";
    car.hidden = !!until || held;
    shp.classList.toggle("wait", held);
  }
  /* one shape per letter, picked at random, none of the last eight again: it says nothing about the key */
  function add() {
    var near = typed.slice(-8).map(function (x) {
        return x.n;
      }),
      n;
    do n = SHAPENAMES[Math.floor(R() * SHAPENAMES.length)];
    while (near.indexOf(n) >= 0);
    var e = el("span", "in", pwShape(n, 40));
    shp.firstChild.append(e);
    typed.push({ n: n, e: e });
  }
  /* they leave like every mark: broken up on the spot, in a layer that nothing slides */
  function wipe() {
    if (typed.length && !RM.matches && !host.hidden) {
      var g = shp.cloneNode(true),
        x = 0,
        y = 0,
        e = shp;
      while (e && e !== host) {
        x += e.offsetLeft;
        y += e.offsetTop;
        e = e.offsetParent;
      }
      g.classList.remove("wait");
      g.classList.add("gone");
      g.style.left = x + "px";
      g.style.top = y + "px";
      g.style.width = shp.offsetWidth + "px";
      host.append(g);
      setTimeout(function () {
        g.remove();
      }, 130 * speed());
    }
    typed = [];
    held = false;
    shp.firstChild.innerHTML = "";
  }
  function clear() {
    wipe();
    inp.value = "";
    state();
  }
  function submit() {
    if (!inp.value || until) return;
    var text = inp.value,
      my = (asked = ++busy);
    inp.value = "";
    held = true;
    say("");
    state();
    o.check(text, function (r) {
      if (my !== asked || !isOpen(host)) return;
      asked = 0;
      if (held || r.ok || r.wait) clear();
      if (r.ok) {
        inp.placeholder = "";
        surge(16);
        close();
        return o.onUnlock && o.onUnlock();
      }
      surge(-14);
      unmosh(m, function () {
        mosh(m, 0);
      });
      if (r.wait) {
        until = Date.now() + r.wait * 1000;
        tick();
      } else
        say(
          "wrong password" + (r.left ? ", " + r.left + (r.left === 1 ? " try" : " tries") + " left" : ""),
        );
      state();
    });
  }
  if (o.field) {
    var A = el("div", "hs-plate hs-plate--r hs-lock-pw"),
      go = el("button", "hs-menu", "unlock");
    inp.type = "text";
    inp.autocomplete = "off";
    inp.spellcheck = false;
    inp.setAttribute("autocapitalize", "off");
    inp.setAttribute("data-1p-ignore", "");
    inp.setAttribute("data-lpignore", "true");
    inp.setAttribute("aria-label", "password");
    go.type = "submit";
    fld.append(inp, shp, car, go);
    cap.append(warn, caps);
    A.append(cap, fld);
    right.append(A);
    fld.addEventListener("submit", function (e) {
      e.preventDefault();
      submit();
    });
    inp.addEventListener("input", function () {
      var n = inp.value.length;
      if (held) wipe();
      if (n > typed.length) {
        if (!asked) say("");
        surge(3);
      }
      while (typed.length < n) add();
      while (typed.length > n) typed.pop().e.remove();
      state();
    });
    inp.addEventListener("select", function () {
      inp.setSelectionRange(inp.value.length, inp.value.length);
    });
    host.addEventListener("keydown", function (e) {
      e.stopPropagation();
      var c = e.getModifierState && e.getModifierState("CapsLock");
      caps.hidden = !c;
      if (e.key === "Escape" || (e.ctrlKey && e.key === "u")) {
        e.preventDefault();
        if (!held) clear();
        inp.focus({ preventScroll: true });
      } else if (
        e.key.length === 1 &&
        !e.ctrlKey &&
        !e.metaKey &&
        e.target !== inp &&
        !(e.key === " " && e.target.tagName === "BUTTON")
      )
        inp.focus({ preventScroll: true });
    });
    host.addEventListener("keyup", function (e) {
      if (e.key === "CapsLock" && e.getModifierState) caps.hidden = !e.getModifierState("CapsLock");
    });
    /* a click never takes the keyboard away from the field */
    host.addEventListener("click", function (e) {
      if (e.detail) inp.focus({ preventScroll: true });
    });
  }
  /* the player: cover, title, position on the dashes, three controls. No cover: a piece of paint that moves while it plays. */
  var M = o.media,
    pl = null;
  if (M) {
    var B = el("div", "hs-plate hs-plate--r hs-lock-media"),
      cv = el("canvas", "hs-lock-cover"),
      tx = el("div", "hs-unit", '<div class="hs-option"></div><div class="hs-small hs-2"></div>'),
      ct = el("div", "hs-lock-ctl hs-unit"),
      play = el("button", "hs-menu-sm", ""),
      at = M.at || 0,
      on = M.playing !== false,
      pos = slider("position", {
        value: at / M.length,
        steps: M.length,
        w: 498,
        format: function (v) {
          return mmss(v * M.length) + " / " + mmss(M.length);
        },
        onChange: function (v) {
          at = v * M.length;
          o.onMedia && o.onMedia("seek", at);
        },
      }),
      art = M.cover
        ? null
        : swirl(cv, { screen: o.root, panel: cv, eye: [0.3, 0.7], seed: M.seed || 77, scale: 60 });
    if (M.cover) {
      cv = el("img", "hs-lock-cover");
      cv.alt = "";
      cv.src = M.cover;
    }
    pl = function (n) {
      if (n) {
        M = n;
        at = n.at || 0;
        if (n.playing != null) on = n.playing;
        art && art.set({ seed: n.seed || 77 });
      }
      tx.firstChild.textContent = M.title;
      tx.lastChild.textContent = M.by || "";
      play.textContent = on ? "pause" : "play";
      art && art.pause(!on);
      pos.set(at / M.length, true);
    };
    [["prev", "previous"], 0, ["next", "next"]].forEach(function (x) {
      if (!x) return ct.append(play);
      var q = el("button", "hs-x", icon(x[0]));
      q.setAttribute("aria-label", x[1]);
      q.addEventListener("click", function () {
        at = 0;
        pl();
        o.onMedia && o.onMedia(x[1]);
      });
      ct.append(q);
    });
    play.addEventListener("click", function () {
      on = !on;
      pl();
      o.onMedia && o.onMedia(on ? "play" : "pause");
    });
    setInterval(function () {
      if (!on || !isOpen(host)) return;
      at++;
      if (at > M.length) at = 0;
      pos.set(at / M.length, true);
    }, 1000);
    pos.classList.add("hs-unit");
    B.append(cv, tx, ct, pos);
    right.append(B);
    pl();
  }
  /* day or night: one button that names the mode it brings. The whole screen changes at once, in the same frame. */
  if (o.field && o.mode) {
    var P = el("div", "hs-plate hs-plate--r hs-lock-mode"),
      mb = el("button", "hs-menu-sm hs-unit", icon("contrast") + "<span></span>");
    mb.type = "button";
    P.append(mb);
    right.append(P);
    var named = function () {
      mb.lastChild.textContent = theme.mode === "night" ? "day mode" : "night mode";
    };
    named();
    theme.on(named);
    mb.addEventListener("click", function () {
      theme.setMode(theme.mode === "night" ? "day" : "night");
      o.onMode && o.onMode(theme.mode);
    });
  }
  function open() {
    if (isOpen(host)) return;
    asked = 0;
    until = 0;
    typed = [];
    held = false;
    shp.firstChild.innerHTML = "";
    inp.value = "";
    say("");
    caps.hidden = true;
    tick();
    show(host, true);
    (host._held || []).forEach(function (h) {
      if (h.effect.target === gr) h.cancel();
    });
    halt && halt();
    halt = dotsIn(gr, o.root);
    if (o.field && m._s && !m._s.n) {
      untape(m, false);
      mosh(m, 560);
    }
    state();
    if (o.field) inp.focus({ preventScroll: true });
  }
  function close() {
    if (!isOpen(host)) return;
    if (!gr.classList.contains("full")) halt && halt();
    clear();
    if (host.contains(document.activeElement)) document.activeElement.blur();
    inp.placeholder = "";
    show(host, false);
  }
  tick();
  state();
  return {
    open: open,
    close: close,
    isOpen: function () {
      return isOpen(host);
    },
    focus: function () {
      inp.focus({ preventScroll: true });
    },
    media: function (n) {
      pl && pl(n);
    },
    say: say,
  };
}
