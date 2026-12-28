/* ── one timer for the whole shell: rounds of focus and rest, and a stopwatch ── */
var RHYTHMS = { "25 / 5": [25, 5, 15], "50 / 10": [50, 10, 30], "15 / 3": [15, 3, 10] };
function two(n) {
  return ("0" + n).slice(-2);
}
var TIMER = (function () {
  var fs = [],
    ends = [],
    iv = 0,
    run = 0,
    ran = 0,
    since = 0;
  /* step: even is focus, odd is rest, the last rest is a long one */
  var T = {
    kind: "pomodoro",
    rhythm: "25 / 5",
    step: 0,
    left: 1500,
    running: false,
    begun: false,
    over: false,
    laps: [],
    phase: function (n) {
      n = n == null ? T.step : n;
      return n % 2 ? (n === 7 ? "long break" : "break") : "focus";
    },
    span: function (n) {
      var r = RHYTHMS[T.rhythm];
      n = n == null ? T.step : n;
      return 60 * r[n % 2 ? (n === 7 ? 2 : 1) : 0];
    },
    elapsed: function () {
      return ran + (since ? Date.now() - since : 0);
    },
    on: function (f) {
      fs.push(f);
      f(T);
    },
    ends: function (f) {
      ends.push(f);
    },
    /* the cell in the bar shows whichever was used last */
    get live() {
      return T.begun || ran > 0 || since > 0;
    },
    get name() {
      return T.kind === "stopwatch" ? "stopwatch" : T.phase();
    },
    get text() {
      var s = T.kind === "stopwatch" ? Math.floor(T.elapsed() / 1000) : T.left;
      return s >= 3600
        ? Math.floor(s / 3600) + ":" + two(Math.floor(s / 60) % 60) + ":" + two(s % 60)
        : two(Math.floor(s / 60)) + ":" + two(s % 60);
    },
    toggle: function () {
      if (T.kind === "stopwatch") {
        if (since) {
          ran += Date.now() - since;
          since = 0;
        } else since = Date.now();
        T.running = !!since;
      } else if (T.over) {
        T.over = false;
        go((T.step + 1) % 8);
        T.running = true;
      } else {
        T.running = !T.running;
        T.begun = true;
      }
      beat2();
    },
    skip: function () {
      T.over = false;
      go((T.step + 1) % 8);
      T.begun = true;
      beat2();
    },
    reset: function () {
      if (T.kind === "stopwatch") {
        ran = since = 0;
        T.laps = [];
      } else {
        go(0);
        T.begun = T.over = false;
      }
      T.running = false;
      T.kind = T.begun ? "pomodoro" : T.kind;
      beat2();
    },
    lap: function () {
      T.laps.unshift(T.elapsed());
      tell();
    },
    use: function (k) {
      if (k === T.kind) return;
      if (T.running) T.toggle();
      T.kind = k;
      T.running = k === "stopwatch" && !!since;
      tell();
    },
    pace: function (r) {
      T.rhythm = r;
      if (!T.running) T.left = T.span();
      tell();
    },
    /* for previews: jump to the last seconds */
    jump: function (s) {
      T.kind = "pomodoro";
      T.left = s;
      T.begun = T.running = true;
      beat2();
    },
  };
  function go(n) {
    T.step = n;
    T.left = T.span();
  }
  function tell() {
    fs = fs.filter(function (f) {
      return f(T) !== false;
    });
  }
  function beat2() {
    clearInterval(iv);
    if (T.running)
      iv = setInterval(function () {
        if (T.kind === "pomodoro" && --T.left <= 0) {
          T.left = 0;
          T.running = false;
          T.over = true;
          clearInterval(iv);
          ends.forEach(function (f) {
            f(T.phase(), T.phase((T.step + 1) % 8), T.span((T.step + 1) % 8) / 60);
          });
        }
        tell();
      }, 1000);
    tell();
  }
  return T;
})();
/* ── readouts over the bar: hover opens one, a click pins it, one at a time over the whole bar ── */
Object.assign(ICO, {
  lock: "M4.500 7V4.500L6.500 2H9.500L11.500 4.500V7M3 7H13V14H3ZM8 9.500V11.500",
  sleep:
    "M6.500 2L3.500 4.500L2.500 8.500L4.500 12L8.500 13.500L12.500 12L13.500 10.500L9.500 10L7 7.500L6.500 4Z",
  hibernate: "M8 1.500V9M4.800 6L8 9.200L11.200 6M2.500 9V13.500H13.500V9",
  exit: "M9 2.500H3V13.500H9M6.500 8H14M11 5L14 8L11 11",
  restart:
    "M12.500 5.200L10.500 3.200L8 2.500L4.800 3.800L3 7L3.300 10L5.500 12.700L9 13.300L12 11.500L13.300 8.500M13 1.800V5.500H9.300",
  chip: "M4 4H12V12H4ZM6.500 1.500V4M9.500 1.500V4M6.500 12V14.500M9.500 12V14.500M1.500 6.500H4M1.500 9.500H4M12 6.500H14.500M12 9.500H14.500M7 7H9V9H7Z",
  power: "M8 1.500V8M5 3.200L2.800 6V10L5.200 13H10.800L13.200 10V6L11 3.200",
  sun: "M8 5L10.2 5.900L11 8L10.200 10.200L8 11L5.900 10.200L5 8L5.900 5.900ZM8 1.500V3M8 13V14.500M1.500 8H3M13 8H14.500M3.500 3.500L4.500 4.500M11.500 11.500L12.500 12.500M12.500 3.500L11.500 4.500M4.500 11.500L3.500 12.500",
  mute: "M2 6H5L8 3V13L5 10H2ZM10.500 6L14 10M14 6L10.500 10",
  nomic: "M6 5V2H10V8H8.500M3.500 7V10L5 11.500H9.500M8 11.500V14M5.500 14H10.500M2 2L14 13.500",
  play: "M4.500 2.500L12.500 8L4.500 13.500Z",
  pause: "M5 3V13M11 3V13",
  up: "M3 10L8 5L13 10",
  chat: "M2 3H14V11H8L4.500 14V11H2ZM4.500 7H5.600M7.500 7H8.600M10.500 7H11.600",
  sync: "M13.500 6.500L11.500 3.500L8 2.500L4 4L2.500 7.500M2.500 9.500L4.500 12.500L8 13.500L12 12L13.500 8.500M13.800 2.500V6.500H10M2.200 13.500V9.500H6",
  shield:
    "M8 1.800L13.500 4V8.500L11.500 12L8 14.200L4.500 12L2.500 8.500V4ZM5.500 8L7.500 10L10.800 5.800",
  key: "M8.500 7.500L14 2M11 5L13 7M3.500 7.500H7L8.500 9V12L7 13.500H3.500L2 12V9Z",
  pad: "M4 4.500H12L14.500 12L12.500 13L10.500 10.500H5.500L3.500 13L1.500 12ZM5.500 6V9M4 7.500H7M10.000 7.500H11.100",
  bolt: "M9.500 1.500L3.500 9H7.500L6.500 14.500L12.500 7H8.500Z",
  hour: "M3.500 2H12.500M3.500 14H12.500M4.500 2V4.500L8 8L11.500 4.500V2M4.500 14V11.500L8 8L11.500 11.500V14",
  keys: "M1.500 4H14.500V12H1.500ZM3.500 6.500H4.600M6.200 6.500H7.300M8.800 6.500H9.900M11.500 6.500H12.600M4.500 9.500H11.500",
  glare: "M2 13.500V6L5 3H14V13.500ZM2 6H5V3M7 7.500H11.500M7 10.500H11.500",
  dock: "M2 2.500H14V13.500H2ZM2 10.500H14M4 12H6",
  rain: "M4.500 9.500H12.500L14 8V6L12.500 4.500H11.500L9.500 1.800H7L5 3.500V4.500H3.500L2 6V8ZM5 11.500L4 14M8.500 11.500L7.500 14M12 11.500L11 14",
  folder: "M2 3.500H6.500L8 5H14V12.500H2Z",
  dice: "M2.500 2.500H13.500V13.500H2.500ZM5.000 5.500H6.100M10.000 5.500H11.100M7.500 8H8.600M5.000 10.500H6.100M10.000 10.500H11.100",
  plus: "M8 3V13M3 8H13",
  tool: "M13.800 4.500L11.500 6.500L9.500 4.500L11.500 2.200L9 1.800L6.500 4.200V6.500L2 11V14H5L9.500 9.500H11.800L14.200 7ZM3.500 12H4.600",
  copy: "M5.500 5.500H13.500V13.500H5.500ZM10.500 5.500V2.500H2.500V10.500H5.500",
  clip: "M4 3H12V14H4ZM6 1.800H10V4H6ZM6 7H10M6 10H10",
  drive: "M2 9L4 3.500H12L14 9V12.500H2ZM2 9H14M11 10.800H12",
  check: "M2.500 8.500L6.500 12.500L13.500 4",
  look: "M1.500 8L4.500 4.500H11.500L14.500 8L11.500 11.500H4.500ZM8 6L10 8L8 10L6 8Z",
  bin: "M3 4.500H13M6 4.500V2.500H10V4.500M4 4.500L5 14H11L12 4.500M7 7V11.500M9 7V11.500",
});
/* two filled marks: pac-man (material design icons, apache 2.0) and arch linux (simple icons, cc0) */
var SOLID = {
  pacman:
    "M12,12L19.07,19.07C15.17,23 8.83,23 4.93,19.07C1,15.17 1,8.84 4.93,4.93C8.83,1 15.16,1 19.07,4.93L12,12M19,10A2,2 0 0,0 17,12A2,2 0 0,0 19,14A2,2 0 0,0 21,12A2,2 0 0,0 19,10Z",
  arch: "M11.39.605C10.376 3.092 9.764 4.72 8.635 7.132c.693.734 1.543 1.589 2.923 2.554-1.484-.61-2.496-1.224-3.252-1.86C6.86 10.842 4.596 15.138 0 23.395c3.612-2.085 6.412-3.37 9.021-3.862a6.61 6.61 0 01-.171-1.547l.003-.115c.058-2.315 1.261-4.095 2.687-3.973 1.426.12 2.534 2.096 2.478 4.409a6.52 6.52 0 01-.146 1.243c2.58.505 5.352 1.787 8.914 3.844-.702-1.293-1.33-2.459-1.929-3.57-.943-.73-1.926-1.682-3.933-2.713 1.38.359 2.367.772 3.137 1.234-6.09-11.334-6.582-12.84-8.67-17.74z",
};
function solid(n) {
  return (
    '<svg class="hs-ico hs-solid" width="16" height="16" viewBox="0 0 24 24" aria-hidden="true"><path d="' +
    SOLID[n] +
    '"/></svg>'
  );
}
function readout(b, pop, frame, o) {
  o = o || {};
  var P = frame._pops || (frame._pops = { cur: null, pin: null }),
    t = 0;
  pop.classList.add("hs-pop");
  pop.hidden = true;
  b.setAttribute("aria-expanded", "false");
  var api = {
    open: function () {
      clearTimeout(t);
      if (P.cur && P.cur !== api) P.cur.close(true);
      P.cur = api;
      var A = o.at && o.at.isConnected ? o.at : b,
        r = A.getBoundingClientRect(),
        F = frame.getBoundingClientRect(),
        s = r.width / A.offsetWidth || 1,
        w = o.w || 264;
      pop.style.width = w + "px";
      pop.style.left =
        clamp((r.left - F.left) / s + (o.mid ? (A.offsetWidth - w) / 2 : 0), 6, frame.offsetWidth - w - 6) +
        "px";
      o.fill && o.fill();
      show(pop, true);
      b.setAttribute("aria-expanded", "true");
    },
    close: function (force) {
      clearTimeout(t);
      if (P.pin === api && !force) return;
      if (P.pin === api) P.pin = null;
      if (P.cur === api) P.cur = null;
      show(pop, false);
      b.setAttribute("aria-expanded", "false");
    },
    pin: function () {
      api.open();
      P.pin = api;
    },
    flip: function () {
      P.pin === api ? api.close(true) : api.pin();
    },
    isOpen: function () {
      return P.cur === api;
    },
    pinned: function () {
      return P.pin === api;
    },
  };
  /* a readout with controls in it waits for the pointer to cross the gap */
  function leave() {
    if (!o.hold) return api.close();
    clearTimeout(t);
    t = setTimeout(api.close, 180);
  }
  if (!o.click) {
    b.addEventListener("pointerenter", function (e) {
      if (e.pointerType !== "touch") api.open();
    });
    b.addEventListener("pointerleave", leave);
    b.addEventListener("focus", function () {
      if (b.matches(":focus-visible")) api.open();
    });
  }
  if (o.hold) {
    pop.addEventListener("pointerenter", function () {
      clearTimeout(t);
    });
    pop.addEventListener("pointerleave", leave);
  }
  function blur(e) {
    if (!pop.contains(e.relatedTarget) && e.relatedTarget !== b && !pop.matches(":hover")) api.close(true);
  }
  b.addEventListener("blur", blur);
  if (o.hold) pop.addEventListener("focusout", blur);
  if (!o.own) b.addEventListener("click", api.flip);
  [b, pop].forEach(function (x) {
    x.addEventListener("keydown", function (e) {
      if (e.key === "Escape" && api.isOpen()) {
        e.stopPropagation();
        api.close(true);
      }
    });
  });
  return api;
}

/* ── what is playing. One player, shared by the bar, its readout and the lockscreen ── */
function demoPlayer(list) {
  var subs = [],
    i = 0,
    P = {
      app: "spotify",
      playing: true,
      at: 72,
      list: list || [
        { title: "start gameee", by: "slate ost", length: 228, seed: 77 },
        { title: "blank slate", by: "slate ost", length: 194, seed: 120 },
        { title: "not for nothing", by: "slate ost", length: 251, seed: 203 },
      ],
    };
  function tell() {
    subs = subs.filter(function (f) {
      return f(P) !== false;
    });
  }
  P.track = P.list[0];
  P.on = function (f) {
    subs.push(f);
    f(P);
  };
  P.toggle = function () {
    P.playing = !P.playing;
    tell();
  };
  P.seek = function (s) {
    P.at = clamp(s, 0, P.track.length);
    tell();
  };
  P.step = function (n) {
    i = (i + n + P.list.length) % P.list.length;
    P.track = P.list[i];
    P.at = 0;
    tell();
  };
  P.next = function () {
    P.step(1);
  };
  P.previous = function () {
    P.at > 4 ? P.seek(0) : P.step(-1);
  };
  setInterval(function () {
    if (!P.playing) return;
    P.at++;
    if (P.at > P.track.length) P.next();
    else tell();
  }, 1000);
  return P;
}
function mediaReadout(P, root) {
  var pop = el("div"),
    top = el("div", "hs-med"),
    cv = el("canvas", "hs-med-c"),
    tx = el("div", "", '<div class="hs-option"></div><div class="hs-small hs-2"></div>'),
    ct = el("div", "hs-med-b"),
    play = el("button", "hs-menu-sm"),
    pos = slider("position", {
      value: 0,
      steps: 400,
      w: 236,
      format: function (v) {
        return mmss(v * P.track.length) + " / " + mmss(P.track.length);
      },
      onChange: function (v) {
        P.seek(v * P.track.length);
      },
    }),
    art,
    seed = null;
  [["prev", "previous"], 0, ["next", "next"]].forEach(function (x) {
    if (!x) return ct.append(play);
    var q = el("button", "hs-x", icon(x[0]));
    q.setAttribute("aria-label", x[1]);
    q.addEventListener("click", P[x[1]]);
    ct.append(q);
  });
  play.addEventListener("click", P.toggle);
  ct.append(el("span", "hs-small hs-2 end"));
  top.append(cv, tx, ct);
  pop.append(top, pos);
  art = swirl(cv, { screen: root, panel: cv, eye: [0.3, 0.7], seed: 77, scale: 60 });
  P.on(function () {
    var T = P.track;
    tx.firstChild.textContent = T.title;
    tx.lastChild.textContent = T.by || "";
    ct.lastChild.textContent = P.app;
    play.textContent = P.playing ? "pause" : "play";
    pos.set(P.at / T.length, true);
    art.pause(!P.playing);
    if (seed !== T.seed) {
      seed = T.seed;
      art.set({ seed: seed || 77 });
    }
  });
  return pop;
}

/* ── weather ── */
function demoWeather() {
  return {
    now: 5,
    feels: 2,
    sky: "cloudy",
    icon: "cloud",
    when: "20:45",
    rows: [
      ["wind", "14 km/h, west"],
      ["rain today", "2.4 mm"],
      ["humidity", "81%"],
      ["sunrise", "08:14"],
      ["pressure", "1012 hPa"],
      ["sunset", "16:47"],
    ],
    /* the next 24 hours: degrees, and the chance of rain */
    from: 21,
    hours: [5, 5, 4, 4, 3, 3, 2, 2, 2, 1, 1, 2, 3, 5, 6, 7, 7, 7, 6, 5, 4, 4, 3, 3],
    rain: [
      0.1, 0.1, 0.2, 0.4, 0.6, 0.7, 0.6, 0.4, 0.2, 0.1, 0, 0, 0, 0, 0, 0.1, 0.1, 0.2, 0.3, 0.3, 0.2, 0.1,
      0.1, 0,
    ],
    days: [
      ["tue", "sun", 7, 1],
      ["wed", "rain", 6, 3],
      ["thu", "rain", 5, 2],
      ["fri", "cloud", 3, -2],
    ],
  };
}
/* two columns an hour, small dots: the degrees are a line, rain stands under it. */
function hours(cv, W) {
  var p = 7,
    up = 13,
    dn = 5,
    n = 48,
    w = n * p,
    h = (up + dn) * p + 8,
    cx = cv.getContext("2d"),
    H = W.hours,
    lo = Math.min.apply(0, H),
    hi = Math.max.apply(0, H);
  cv.style.width = w + "px";
  cv.style.height = h + "px";
  cv.width = w * 2;
  cv.height = h * 2;
  cv.setAttribute("role", "img");
  cv.setAttribute("aria-label", "next 24 hours: " + lo + " to " + hi + " degrees");
  function at(L, i) {
    var x = clamp(i / 2 - 0.25, 0, L.length - 1),
      k = Math.floor(x),
      t = x - k;
    t = t * t * (3 - 2 * t);
    return L[k] + ((k + 1 < L.length ? L[k + 1] : L[k]) - L[k]) * t;
  }
  function dot(x, y, r, c) {
    cx.fillStyle = c;
    cx.beginPath();
    cx.arc(x, y, r, 0, 7);
    cx.fill();
  }
  function draw() {
    var a = token("accent"),
      k = token("ink"),
      un = token("slit"),
      row = [],
      i,
      j;
    cx.setTransform(2, 0, 0, 2, 0, 0);
    cx.clearRect(0, 0, w, h);
    for (i = 0; i < n; i++) row.push(Math.round((1 - (at(H, i) - lo) / (hi - lo || 1)) * (up - 1)));
    row.forEach(function (r, i) {
      var x = i * p + p / 2,
        prev = i ? row[i - 1] : r,
        m = Math.round(at(W.rain, i) * dn);
      for (j = 0; j < up; j++) {
        var on = j === r || (j > Math.min(r, prev) && j < Math.max(r, prev));
        if (on || (i % 2 === 0 && j % 2 === 0)) dot(x, j * p + p / 2, on ? 2.7 : 1, on ? a : un);
      }
      for (j = 0; j < dn; j++)
        if (j < m || (i % 2 === 0 && j % 2 === 0))
          dot(x, 8 + (up + dn - j - 0.5) * p, j < m ? 2.4 : 1, j < m ? k : un);
    });
  }
  draw();
  theme.on(draw);
}
function weatherReadout(W) {
  var pop = el("div", "hs-wx"),
    cv = el("canvas"),
    two = function (n) {
      return ("0" + (n % 24)).slice(-2);
    };
  pop.innerHTML =
    '<div class="hs-from"><span class="hs-title">weather</span><span class="hs-small hs-2 end">home, ' +
    W.when +
    '</span></div><div class="hs-wx-now">' +
    icon(W.icon) +
    '<b class="hs-title">' +
    W.now +
    '</b><span class="hs-option">°C, ' +
    W.sky +
    '</span><span class="hs-small hs-2">feels like ' +
    W.feels +
    " °C</span></div>";
  pop.append(cv);
  hours(cv, W);
  pop.append(
    el(
      "div",
      "hs-wx-h hs-small hs-2",
      [0, 6, 12, 18]
        .map(function (n) {
          return "<span>" + two(W.from + n) + "</span>";
        })
        .join(""),
    ),
    el(
      "dl",
      "hs-wx-s hs-small",
      W.rows
        .map(function (r) {
          return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>";
        })
        .join(""),
    ),
    el(
      "div",
      "hs-wx-d",
      W.days
        .map(function (d) {
          return (
            '<div><span class="hs-small hs-2">' +
            d[0] +
            "</span>" +
            icon(d[1]) +
            '<span class="hs-small"><b>' +
            d[2] +
            "</b> / " +
            d[3] +
            "</span></div>"
          );
        })
        .join(""),
    ),
  );
  return pop;
}

/* ── system tray: the programs that stay. In the shell the icon is the program's own, in one ink ── */
var TRAY = [
  { n: "discord", i: "chat", s: "3 unread", ask: 1, m: ["mute", "status: online", "quit"] },
  {
    n: "nextcloud",
    i: "sync",
    s: "everything is in sync",
    m: ["open folder", "pause sync", "settings", "quit"],
  },
  { n: "proton vpn", i: "shield", s: "connected, zurich", m: ["disconnect", "fastest server", "quit"] },
  { n: "keepassxc", i: "key", s: "locked", off: 1, m: ["unlock", "generate a password", "quit"] },
  { n: "steam", i: "pad", s: "1 update is loading", off: 1, m: ["library", "downloads", "exit"] },
  { n: "udiskie", i: "drive", s: "backup disk is mounted", off: 1, m: ["browse", "eject", "quit"] },
];
/* Cuts: how a window of paint ends. Seven of them, so that no two menus share a pair. Each is drawn for a strip W long and H
 high that ends at the right. g is a gap, s a piece, both come from the size of the strip. to turns it: right, left, up, down. */
var CUTS = {
  two: function (W, H, g, s, B) {
    var e = s * 3.4;
    B(0, W - e - 2 * s - 3 * g);
    B(W - e - 2 * s - 2 * g, s);
    B(W - e - s - g, s);
    B(W - e, e, 0, 0.75 * e, Math.min(0.37 * H, 0.55 * e));
  },
  tally: function (W, H, g, s, B) {
    var x = W;
    [0.5, 0.9, 1.4, 2.1, 3.1, 4.6].forEach(function (k) {
      if (W - x + k * s > W * 0.6) return;
      B(x - k * s, k * s);
      x -= k * s + g;
    });
    B(0, x);
  },
  slash: function (W, H, g, s, B, P) {
    var k = Math.min(H * 0.6, W * 0.2, 60),
      x = W - 2 * g - 3.8 * s - k;
    P([
      [0, 0],
      [x + k, 0],
      [x, H],
      [0, H],
    ]);
    [1.4, 2.4].forEach(function (n) {
      P([
        [x + g + k, 0],
        [x + g + n * s + k, 0],
        [x + g + n * s, H],
        [x + g, H],
      ]);
      x += g + n * s;
    });
  },
  gap: function (W, H, g, s, B, P, O) {
    var m = W * 0.66,
      w = Math.min(Math.max(3 * g, H * 0.7), W * 0.2, 40),
      c = Math.min(s * 1.6, W * 0.1),
      h = Math.min(H * 0.45, 2 * c);
    P([
      [0, 0],
      [m, 0],
      [m, H - h],
      [m - c, H],
      [0, H],
    ]);
    P([
      [m + w + c, 0],
      [W, 0],
      [W, H],
      [m + w, H],
      [m + w, h],
    ]);
    O(m + w / 2, H / 2, Math.min(w * 0.26, H * 0.3));
  },
  rake: function (W, H, g, s, B, P) {
    var k = Math.min(H * 0.6, W * 0.2, 60),
      x = W - k;
    [0.6, 1, 1.6, 2.4, 3.4].forEach(function (n) {
      var w = n * s;
      if (W - x + w > W * 0.6) return;
      P([
        [x - w + k, 0],
        [x + k, 0],
        [x, H],
        [x - w, H],
      ]);
      x -= w + g;
    });
    P([
      [0, 0],
      [x + k, 0],
      [x, H],
      [0, H],
    ]);
  },
  ends: function (W, H, g, s, B, P) {
    var e = Math.min(s * 3.4, W * 0.28),
      c = e * 0.65,
      h = Math.min(H * 0.5, c * 1.4);
    P([
      [c, 0],
      [e, 0],
      [e, H],
      [0, H],
      [0, h],
    ]);
    B(e + g, W - 2 * e - 2 * g);
    P([
      [W - e, 0],
      [W, 0],
      [W, H - h],
      [W - c, H],
      [W - e, H],
    ]);
  },
  arrow: function (W, H, g, s, B, P) {
    var k = Math.min(H * 0.4, W * 0.15, 30),
      h = H / 2,
      x = W - k - 2 * g - 3.8 * s;
    P([
      [0, 0],
      [x, 0],
      [x + k, h],
      [x, H],
      [0, H],
    ]);
    [2.4, 1.4].forEach(function (n) {
      var a = x + g,
        b = a + n * s;
      P([
        [a, 0],
        [b, 0],
        [b + k, h],
        [b, H],
        [a, H],
        [a + k, h],
      ]);
      x = b;
    });
  },
};
function cut(e, kind, to) {
  var was = "";
  to = to || "right";
  function draw() {
    var w = e.offsetWidth,
      h = e.offsetHeight,
      d = "",
      v = to === "up" || to === "down",
      W = v ? h : w,
      H = v ? w : h,
      back = to === "left" || to === "up";
    if (!w || !h || was === w + "x" + h) return;
    was = w + "x" + h;
    var thin = H < 14,
      f = clamp(W / 330, 0.5, 1),
      g = thin ? 4 : 7 * f,
      s = thin ? 6 : 10 * f;
    function at(x, y) {
      x = back ? W - x : x;
      return v ? y.toFixed(1) + " " + x.toFixed(1) : x.toFixed(1) + " " + y.toFixed(1);
    }
    function P(L) {
      d +=
        "M" +
        L.map(function (q) {
          return at(q[0], q[1]);
        }).join("L") +
        "Z";
    }
    /* from x, w wide, from the height y down to y2, with the upper outer corner clipped by c, h */
    function B(x, w, y, c, h, y2) {
      y = y || 0;
      c = c || 0;
      h = h || 0;
      y2 = y2 || H;
      P([
        [x, y],
        [x + w - c, y],
        [x + w, y + h],
        [x + w, y2],
        [x, y2],
      ]);
    }
    function O(x, y, r) {
      r = r.toFixed(1);
      d +=
        "M" +
        at(x - r, y) +
        "A" +
        r +
        " " +
        r +
        " 0 1 1 " +
        at(x + +r, y) +
        "A" +
        r +
        " " +
        r +
        " 0 1 1 " +
        at(x - r, y) +
        "Z";
    }
    CUTS[kind](W, H, g, s, B, P, O);
    var m =
      'url("data:image/svg+xml,' +
      encodeURIComponent(
        '<svg xmlns="http://www.w3.org/2000/svg" width="' +
          w +
          '" height="' +
          h +
          '"><path d="' +
          d +
          '"/></svg>',
      ) +
      '") 0 0 / 100% 100% no-repeat';
    e.style.webkitMask = m;
    e.style.mask = m;
  }
  e.dataset.cut = kind;
  new ResizeObserver(draw).observe(e);
  return e;
}
/* a strip of paint as thin as the frame of snip */
function strip(root, seed, kind) {
  var s = el("div", "hs-thin"),
    c = el("canvas");
  s.append(c);
  swirl(c, { screen: root, panel: s, eye: [0.7, 0.5], seed: seed || 52, scale: 40 });
  return cut(s, kind || "two");
}
/* The slider: rows of small dots. What is reached grows together into one thick bar of a single ink. Its edge
 is ragged, dot by dot. The loose dots after it carry the gradient, each in one flat color, and end in the ground. */
function grain(label, o) {
  o = Object.assign({ w: 194, rows: 4, p: 5, steps: 20, format: pct, tail: 14, neck: 0.4, rag: 5 }, o);
  var p = o.p,
    R = o.rows,
    N = Math.floor(o.w / p),
    W = N * p,
    H = R * p,
    r = p * 0.44,
    v = clamp(o.value || 0, 0, 1),
    seen = v,
    mute = false,
    raf = 0,
    d = el("div", "hs-grain"),
    cv = el("canvas"),
    g = cv.getContext("2d"),
    rag = o.rag;
  d.append(cv);
  d.style.width = W + "px";
  cv.style.width = W + "px";
  cv.style.height = H + "px";
  d.tabIndex = 0;
  d.setAttribute("role", "slider");
  d.setAttribute("aria-label", label);
  d.setAttribute("aria-valuemin", 0);
  d.setAttribute("aria-valuemax", 100);
  function key(x, y) {
    var n = Math.sin(x * 12.9 + y * 78.2) * 43758.5;
    return x + (n - Math.floor(n)) * rag;
  }
  function draw() {
    var k = Math.min(3, devicePixelRatio || 1),
      on = [],
      x,
      y,
      e = seen * (N + rag),
      A = token(mute ? "ink-2" : "accent-fill"),
      B = token("swirl-2"),
      C = token("slit");
    if (cv.width !== W * k) {
      cv.width = W * k;
      cv.height = H * k;
    }
    for (x = 0; x < N; x++) for (y = 0; y < R; y++) on[x * R + y] = key(x, y) < e - 0.001;
    var is = function (x, y) {
      return x >= 0 && y >= 0 && x < N && y < R && on[x * R + y];
    };
    g.setTransform(k, 0, 0, k, 0, 0);
    g.clearRect(0, 0, W, H);
    g.fillStyle = A;
    g.beginPath();
    var q = r * o.neck,
      h = p / 2;
    for (x = 0; x < N; x++)
      for (y = 0; y < R; y++) {
        if (!is(x, y)) continue;
        var X = x * p + h,
          Y = y * p + h;
        if (is(x + 1, y)) {
          g.moveTo(X, Y - r);
          g.quadraticCurveTo(X + h, Y - q, X + p, Y - r);
          g.lineTo(X + p, Y + r);
          g.quadraticCurveTo(X + h, Y + q, X, Y + r);
          g.closePath();
        }
        if (is(x, y + 1)) {
          g.moveTo(X + r, Y);
          g.quadraticCurveTo(X + q, Y + h, X + r, Y + p);
          g.lineTo(X - r, Y + p);
          g.quadraticCurveTo(X - q, Y + h, X - r, Y);
          g.closePath();
        }
      }
    g.fill();
    for (x = 0; x < N; x++)
      for (y = 0; y < R; y++) {
        var lit = is(x, y),
          held = lit && (is(x + 1, y) || is(x - 1, y) || is(x, y + 1) || is(x, y - 1)),
          t = clamp((key(x, y) - e + rag) / (o.tail + rag), 0, 1),
          s = 1;
        if (held) g.fillStyle = A;
        else {
          g.fillStyle =
            mute || seen < 0.001 ? C : t < 0.4 ? mix(A, B, t / 0.4) : mix(B, C, (t - 0.4) / 0.6);
          s = lit ? 1 : seen < 0.001 ? 0.5 : 0.84 - 0.34 * t;
        }
        g.beginPath();
        g.arc(x * p + h, y * p + h, r * s, 0, 7);
        g.fill();
      }
  }
  function run() {
    raf = 0;
    seen += (v - seen) * 0.4;
    if (Math.abs(v - seen) < 0.002 || RM.matches || !cv.isConnected) seen = v;
    draw();
    if (seen !== v) raf = requestAnimationFrame(run);
  }
  function set(x, quiet) {
    v = clamp(Math.round(x * o.steps) / o.steps, 0, 1);
    if (!cv.isConnected || RM.matches || document.hidden) {
      seen = v;
      draw();
    } else if (!raf) raf = requestAnimationFrame(run);
    d.setAttribute("aria-valuenow", Math.round(v * 100));
    d.setAttribute("aria-valuetext", o.format(v));
    if (!quiet) o.onChange && o.onChange(v);
  }
  function at(e) {
    var b = d.getBoundingClientRect();
    set((e.clientX - b.left) / b.width);
  }
  d.addEventListener("pointerdown", function (e) {
    d.setPointerCapture(e.pointerId);
    at(e);
  });
  d.addEventListener("pointermove", function (e) {
    if (e.buttons) at(e);
  });
  d.addEventListener(
    "wheel",
    function (e) {
      e.preventDefault();
      e.stopPropagation();
      set(v + (e.deltaY < 0 ? 1 : -1) / Math.min(o.steps, 50));
    },
    { passive: false },
  );
  d.addEventListener("keydown", function (e) {
    var k = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
    if (k) {
      e.preventDefault();
      set(v + k / Math.min(o.steps, 50));
    }
  });
  theme.on(draw);
  set(v, true);
  d.set = set;
  d.value = function () {
    return v;
  };
  d.mute = function (m) {
    mute = !!m;
    draw();
  };
  return d;
}
function tray(host, o) {
  o = o || {};
  var L = (o.items || TRAY).map(function (x) {
      return Object.assign({}, x);
    }),
    pop = el("div", "hs-tray-p"),
    bands = {},
    more = el("button", "", icon("up")),
    at = null,
    R,
    cur = null,
    O = { w: 300, hold: 1, own: 1, click: 1, fill: fill, mid: 1 };
  host.classList.add("hs-cell", "hs-tray");
  host.setAttribute("aria-label", "system tray");
  (o.pops || host).append(pop);
  function row(x) {
    var r = el("div", "hs-tray-r"),
      b = el("button", "", icon(x.i) + "<span><b>" + esc(x.n) + "</b><i>" + esc(x.s) + "</i></span>"),
      p = el("button", "hs-x hs-pin", icon("pin"));
    p.setAttribute("aria-label", "keep " + x.n + " in the bar");
    p.setAttribute("aria-pressed", !x.off);
    p.addEventListener("click", function () {
      x.off = !x.off;
      p.setAttribute("aria-pressed", !x.off);
      draw();
    });
    b.addEventListener("click", function () {
      act(x);
    });
    b.addEventListener("contextmenu", function (e) {
      e.preventDefault();
      menuOf(x);
    });
    r.append(b, p);
    return r;
  }
  function act(x) {
    x.ask = 0;
    draw();
    R.close(true);
    o.onActivate && o.onActivate(x.n);
  }
  /* at: name while the pointer is on an icon, menu after a right click, all behind the arrow */
  function fill() {
    pop.innerHTML = "";
    pop.toggleAttribute("data-strip", at !== "name");
    if (at !== "name") {
      var kd = at === "all" ? "two" : ["slash", "arrow", "gap", "rake"][L.indexOf(cur) % 4];
      pop.append((bands[kd] = bands[kd] || strip(o.root, 52 + kd.length * 7, kd)));
    }
    if (at === "all")
      return L.forEach(function (x) {
        pop.append(row(x));
      });
    pop.append(el("div", "hs-head", esc(cur.n)), el("div", "hs-small hs-2", esc(cur.s)));
    if (at !== "menu") return;
    var w = el("div", "hs-tray-m");
    cur.m.forEach(function (m) {
      var b = el("button", "hs-row hs-option", esc(m));
      b.addEventListener("click", function () {
        R.close(true);
      });
      w.append(b);
    });
    pop.append(w);
  }
  function to(mode, x) {
    at = mode;
    cur = x;
    O.at = x && x.b;
    O.w = mode === "all" ? 300 : 232;
    mode === "name" ? R.open() : R.pin();
  }
  function menuOf(x) {
    to("menu", x);
  }
  function draw() {
    host.innerHTML = "";
    L.forEach(function (x) {
      if (x.off && !x.ask) return;
      var b = (x.b = el("button", x.ask ? "ask" : "", icon(x.i)));
      b.setAttribute("aria-label", x.n + ", " + x.s);
      b.addEventListener("pointerenter", function () {
        if (!R.pinned()) to("name", x);
      });
      b.addEventListener("click", function () {
        act(x);
      });
      b.addEventListener("contextmenu", function (e) {
        e.preventDefault();
        menuOf(x);
      });
      host.append(b);
    });
    host.append(more);
  }
  more.setAttribute("aria-label", "all programs in the tray");
  R = readout(host, pop, o.bar || host, O);
  host.addEventListener("pointerleave", function () {
    if (at === "name") R.close();
  });
  more.addEventListener("click", function () {
    R.pinned() && at === "all" ? R.close(true) : to("all");
  });
  draw();
  return {
    open: function (n) {
      var x = L.filter(function (x) {
        return x.n === n;
      })[0];
      to(x ? "menu" : "all", x);
    },
  };
}

/* ── levels: what a key just changed. The bar bulges, says it, and is flat again ── */
var LEVELS = {
  volume: ["speaker", "mute"],
  light: ["sun", "sun"],
  mic: ["mic", "nomic"],
  gamma: ["contrast", "contrast"],
  keyboard: ["keys", "keys"],
  layout: ["keys"],
  "caps lock": ["keys"],
  charging: ["bolt"],
  power: ["bolt"],
  "game mode": ["pad"],
  bar: ["dock"],
};
function levels(host, o) {
  o = Object.assign({ life: 1200 }, o);
  host.classList.add("hs-lift", "hs-lev");
  host.hidden = true;
  host.setAttribute("role", "status");
  var ic = el("span"),
    name = el("span", "hs-head"),
    val = el("b", "hs-option"),
    sl = null,
    body = el("span", "hs-lev-s"),
    cur = "",
    t = 0,
    held = false,
    sets = {};
  host.append(ic, name, body, val);
  function later() {
    clearTimeout(t);
    if (!held && o.life)
      t = setTimeout(function () {
        show(host, false);
      }, o.life);
  }
  host.addEventListener("pointerenter", function () {
    held = true;
    clearTimeout(t);
  });
  host.addEventListener("pointerleave", function () {
    held = false;
    later();
  });
  /* v: 0 to 1, true or false, or words. Always in the middle of the bar, whatever changed it */
  function say(k, v, x) {
    x = x || {};
    var I = LEVELS[k] || LEVELS.volume,
      num = typeof v === "number",
      off = !!x.muted || v === false;
    ic.innerHTML = icon(off && I[1] ? I[1] : I[0]);
    name.textContent = k;
    host.toggleAttribute("data-off", off);
    if (cur !== k + num) {
      cur = k + num;
      body.innerHTML = "";
      sl = null;
      if (num) {
        sl = grain(k, {
          w: 324,
          p: 6,
          tail: 16,
          onChange: function (n) {
            val.textContent = pct(n);
            host.removeAttribute("data-off");
            sl.mute(false);
            sets[k] && sets[k](n);
            later();
          },
        });
        body.append(sl);
      } else if (typeof v === "boolean") body.innerHTML = '<span class="hs-lev-l">' + LINK + "</span>";
    }
    if (sl) {
      sl.mute(off);
      sl.set(v, true);
    }
    if (typeof v === "boolean") body.firstChild.setAttribute("aria-pressed", v);
    if (x.set) sets[k] = x.set;
    val.textContent = off && num ? "muted" : num ? pct(v) : v === true ? "on" : v === false ? "off" : v;
    show(host, true);
    later();
  }
  return {
    say: say,
    hide: function () {
      clearTimeout(t);
      show(host, false);
    },
  };
}

/* ── hot corners: paint wells up while you push into the corner. When it is full, the corner has fired ── */
function corners(root, o) {
  o = Object.assign({ hold: 220, tl: null, tr: null, bl: null, br: null }, o);
  var off = false,
    all = {};
  ["tl", "tr", "bl", "br"].forEach(function (k) {
    var C = o[k];
    if (!C) return;
    var h = el("div", "hs-corner hs-corner--" + k),
      p = el("div", "hs-corner-p"),
      w = el("div", "hs-corner-w"),
      cv = el("canvas"),
      n = el("span", "hs-corner-n hs-head", esc(C.name)),
      t = 0;
    w.append(cv);
    p.append(w);
    h.append(p, n);
    root.append(h);
    swirl(cv, {
      screen: o.root || root,
      panel: h,
      eye: [k[1] === "l" ? 0 : 1, k[0] === "t" ? 0 : 1],
      seed: 40 + k.charCodeAt(1),
      scale: 60,
    });
    h.style.setProperty("--hold", o.hold + "ms");
    function fire() {
      clearTimeout(t);
      t = 0;
      h.classList.remove("on");
      C.act();
    }
    h.addEventListener("pointerenter", function (e) {
      if (off || e.buttons || (C.when && !C.when())) return;
      h.classList.add("on");
      swKick();
      clearTimeout(t);
      t = setTimeout(fire, o.hold * speed());
    });
    h.addEventListener("pointerleave", function () {
      clearTimeout(t);
      t = 0;
      h.classList.remove("on");
    });
    h.addEventListener("click", function () {
      if (t) fire();
    });
    all[k] = h;
  });
  return {
    off: function (v) {
      off = v !== false;
    },
    el: all,
  };
}

/* ── battery: two warnings, and a last one that acts ──
 low says what is left and offers power saver. empty counts down and hibernates, unless you say no. At the very end there is no no. */
function battery(T, V, o) {
  o = Object.assign({ low: 0.2, empty: 0.05, wait: 60, end: 0.02, last: 20 }, o);
  var said = {},
    last = null;
  function low() {
    return T.push({
      app: "battery",
      icon: "bolt",
      title: pct(V.batt) + " left",
      body: "about " + V.left + ". saver would make it " + (o.longer || "40 min more") + ".",
      urgent: true,
      action: "power saver",
      onAction: function () {
        o.onSaver && o.onSaver();
      },
    });
  }
  function empty(last2) {
    var n = last2 ? o.last : o.wait,
      cv = el("canvas"),
      t = (last = T.push({
        app: "battery",
        title: pct(V.batt) + " left",
        body: "hibernates in " + n + " s",
        critical: true,
        firm: last2,
        extra: cv,
        actions: last2 ? ["now"] : ["now", "not yet"],
        onAction: function (x, w) {
          clearInterval(iv);
          if (w === "now") o.onHibernate && o.onHibernate();
        },
      })),
      iv = setInterval(function () {
        if (t.gone) return clearInterval(iv);
        if (--n <= 0) {
          clearInterval(iv);
          t.drop();
          return o.onHibernate && o.onHibernate();
        }
        t.body("hibernates in " + n + " s");
        o.onTick && o.onTick(n);
      }, 1000);
    trace(cv, {
      mode: "battery",
      value: function () {
        return V.batt;
      },
      cols: 40,
      rows: 6,
      pitch: 6,
    });
    return t;
  }
  return {
    low: low,
    empty: empty,
    plug: function (on) {
      if (last && !last.gone) last.drop();
      o.onTick && o.onTick(0);
      o.levels && o.levels.say("charging", on ? pct(V.batt) : false);
    },
    watch: function () {
      if (V.batt > o.low + 0.02) said = {};
      if (V.batt <= o.low && !said.low) {
        said.low = 1;
        low();
      }
      if (V.batt <= o.empty && !said.empty) {
        said.empty = 1;
        empty();
      }
      if (V.batt <= o.end && !said.end) {
        said.end = 1;
        if (last && !last.gone) last.drop();
        empty(true);
      }
    },
  };
}
