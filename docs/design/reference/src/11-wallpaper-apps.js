/* PICS, the drawn pictures of the preview, is left out. In the shell they come from a folder. */
var PICC = {};
function picture(k, w, h) {
  var id = k + w + "x" + h;
  if (PICC[id]) return PICC[id];
  var c = el("canvas");
  c.width = w;
  c.height = h;
  PICS[k][2](c.getContext("2d"), w, h, rnd(k.length * 977 + k.charCodeAt(1) * 31));
  return (PICC[id] = c);
}
/* cover: fills the box, keeps the shape, centres what is cut */
function cover(g, img, x, y, w, h, W, H, X, Y) {
  var k = Math.max(W / img.width, H / img.height);
  g.save();
  g.beginPath();
  g.rect(x, y, w, h);
  g.clip();
  g.drawImage(
    img,
    X + (W - img.width * k) / 2,
    Y + (H - img.height * k) / 2,
    img.width * k,
    img.height * k,
  );
  g.restore();
}
/* the inks of a picture: the one that covers most, its furthest neighbour, the loudest light one, the palest. And an accent. */
function inksOf(img) {
  var c = el("canvas"),
    g,
    B = [],
    d,
    i;
  c.width = 64;
  c.height = 36;
  g = c.getContext("2d", { willReadFrequently: true });
  g.drawImage(img, 0, 0, 64, 36);
  d = g.getImageData(0, 0, 64, 36).data;
  for (i = 0; i < d.length; i += 4) {
    var h = hsl(toHex([d[i] / 255, d[i + 1] / 255, d[i + 2] / 255])),
      k = Math.round(h[0] / 24) % 15,
      w = h[1] * (1 - Math.abs(2 * h[2] - 1));
    var b = B[k] || (B[k] = { w: 0, s: 0, x: 0, y: 0, l: 0, h: 0 });
    b.w += w + 0.002;
    b.x += Math.cos((h[0] * Math.PI) / 180) * (w + 0.002);
    b.y += Math.sin((h[0] * Math.PI) / 180) * (w + 0.002);
    b.s += h[1] * (w + 0.002);
    b.l += h[2] * (w + 0.002);
  }
  B = B.filter(Boolean)
    .map(function (b) {
      return {
        h: ((Math.atan2(b.y, b.x) * 180) / Math.PI + 360) % 360,
        s: b.s / b.w,
        l: b.l / b.w,
        w: b.w,
      };
    })
    .sort(function (a, b) {
      return b.w - a.w;
    });
  var a = B[0],
    far = function (p, q) {
      var x = Math.abs(p - q) % 360;
      return Math.min(x, 360 - x);
    };
  var second = B.slice(1).sort(function (p, q) {
    return q.w * far(q.h, a.h) - p.w * far(p.h, a.h);
  })[0];
  if (!second || far(second.h, a.h) < 22) second = { h: a.h + 40, s: a.s };
  var third = B.filter(function (p) {
    return p !== a && far(p.h, a.h) > 18 && far(p.h, second.h) > 18;
  }).sort(function (p, q) {
    return q.w * q.l * (p.h > 25 && p.h < 70 ? 1 : 1.6) - p.w * p.l * (q.h > 25 && q.h < 70 ? 1 : 1.6);
  })[0] || { h: second.h + 40, s: 0.9 };
  var S = function (s) {
    return clamp(s * 1.15, 0.45, 0.92);
  };
  return {
    swirl: [
      fromHsl(a.h, S(a.s), 0.37),
      fromHsl(second.h, S(second.s), 0.47),
      fromHsl(third.h, Math.max(0.8, S(third.s)), 0.62),
      fromHsl(third.h, 0.5, 0.9),
    ],
    accent: fromHsl(a.h, S(a.s), 0.42),
  };
}

/* ── wallpaper menu: run's sibling. The name on top, the folder as slats below; the one you are on stands open ── */
function wallpaperMenu(host, o) {
  o = Object.assign({ folder: "~/pictures/walls" }, o);
  host.classList.add("hs-pics");
  var top = el("div", "hs-run-top"),
    a = el("canvas"),
    b = el("canvas"),
    I = el("input", "hs-in"),
    P = el("div", "hs-pics-b"),
    row = el("div", "hs-pics-s"),
    foot = el("div", "hs-pics-f"),
    info = el("div", "hs-pics-i", '<div class="hs-head"></div><div class="hs-small hs-2"></div>'),
    btns = el("div", "hs-btns"),
    use = el("button", "hs-menu-sm", "use");
  I.placeholder = "find a picture";
  I.setAttribute("aria-label", "find a picture");
  I.spellcheck = false;
  row.setAttribute("role", "listbox");
  row.setAttribute("aria-label", "pictures");
  top.append(a, I, b);
  foot.append(info, btns, use);
  P.append(row, foot);
  host.append(top, P);
  cut(a, "two");
  cut(b, "ends");
  var s = { screen: o.root, panel: top, eye: [0.06, 0.2], seed: 23 };
  swirl(a, s);
  swirl(b, Object.assign({}, s, { eye: [0.94, 0.8], seed: 37 }));
  var LIVE = [
      { k: "slate", n: "slate", x: "the date, the dots and the paint. moves" },
      { k: "swirl", n: "swirl", x: "paint from edge to edge. moves" },
    ],
    ALL = LIVE.concat(
      Object.keys(PICS).map(function (k) {
        return { k: k, n: PICS[k][0], x: PICS[k][1] + ", " + o.folder, pic: 1 };
      }),
    ),
    view = ALL,
    at = 0,
    used = o.used || "slate",
    S = { fit: "screen", colors: false, each: "never", on: "both screens" },
    prev = null;
  function step(list, v) {
    return list[(list.indexOf(v) + 1) % list.length];
  }
  var again = function () {
    if (cur(used).pic) apply(cur(used), true);
  };
  var tf = tile("fit", {
      state: S.fit,
      act: function () {
        S.fit = step(["screen", "column"], S.fit);
        tf.state(S.fit);
        again();
      },
    }),
    sw = el("i", "hs-swatches"),
    tc = tile("its colors", {
      extra: sw,
      on: 0,
      onChange: function (v) {
        S.colors = v;
        colors(cur(used));
      },
    }),
    te = tile("change", {
      state: S.each,
      act: function () {
        S.each = step(["never", "every hour", "every day", "at login"], S.each);
        te.state(S.each);
      },
    }),
    ts = tile("on", {
      state: S.on,
      act: function () {
        S.on = step(["both screens", "this screen"], S.on);
        ts.state(S.on);
      },
    }),
    tr = tile("random", {
      icon: "dice",
      act: function () {
        random();
      },
    });
  btns.append(tf, tc, te, ts, tr);
  function cur(k) {
    return ALL.filter(function (x) {
      return x.k === k;
    })[0];
  }
  function swatches(x) {
    var c = x && x.pic ? inksOf(picture(x.k, 568, 320)).swirl : theme.get("swirl");
    sw.innerHTML = c
      .map(function (v) {
        return '<u style="background:' + v + '"></u>';
      })
      .join("");
  }
  function colors(x) {
    if (S.colors && x.pic) {
      if (!prev)
        prev = [theme.custom("swirl") && theme.get("swirl"), theme.custom("accent") && theme.get("accent")];
      var i = inksOf(picture(x.k, 568, 320));
      theme.set("swirl", i.swirl);
      theme.set("accent", i.accent);
    } else if (prev) {
      theme.set("swirl", prev[0] || null);
      theme.set("accent", prev[1] || null);
      prev = null;
    }
  }
  function apply(x, stay) {
    used = x.k;
    colors(x);
    if (o.onUse)
      o.onUse(
        x.pic ? "picture" : x.k,
        x.pic ? { img: picture(x.k, 1920, 1080), fit: S.fit, name: x.n } : null,
      );
    mark2();
    if (!stay) o.onClose && o.onClose();
  }
  function random() {
    var L = ALL.filter(function (x) {
        return x.pic && x.k !== used;
      }),
      x = L[Math.floor(Math.random() * L.length)];
    if (!host.hidden) {
      I.value = "";
      find();
      pick(view.indexOf(x));
    }
    apply(x, true);
    return x;
  }
  /* a slat is the middle of its picture. Two of them are live, and move */
  function slat(x) {
    var c = el("button", "hs-slat");
    c.setAttribute("role", "option");
    c.setAttribute("aria-label", x.n);
    c.tabIndex = -1;
    if (x.pic) {
      var im = el("canvas");
      im.width = 568;
      im.height = 320;
      im.getContext("2d").drawImage(picture(x.k, 568, 320), 0, 0);
      c.append(im);
    } else if (x.k === "swirl") {
      var v = el("canvas");
      c.append(v);
      swirl(v, { screen: o.root, panel: v, seed: 44, scale: 24 });
    } else {
      var m = el("div", "hs-slat-m"),
        q = el("div", "hs-slat-c"),
        u = el("canvas"),
        t = el("span"),
        w = el("canvas"),
        d = el("div", "hs-slat-d");
      q.append(u, t, w);
      m.append(d, q);
      c.append(m);
      dots(d, FIELD, { pitch: 12 });
      swirl(u, { screen: o.root, panel: q, seed: 31, scale: 60 });
      swirl(w, { screen: o.root, panel: q, seed: 31, scale: 60 });
    }
    c.append(el("i"));
    c.addEventListener("click", function () {
      var i = view.indexOf(x);
      if (i === at) apply(x);
      else {
        pick(i);
        I.focus({ preventScroll: true });
      }
    });
    x.el = c;
    return c;
  }
  function mark2() {
    ALL.forEach(function (x) {
      x.el && x.el.toggleAttribute("data-used", x.k === used);
    });
    say();
  }
  function say() {
    var x = view[at];
    info.firstChild.textContent = x ? x.n : "no picture by that name";
    info.lastChild.textContent = x ? x.x + (x.k === used ? ". in use" : "") : o.folder;
    use.style.visibility = x && x.k !== used ? "" : "hidden";
  }
  function pick(i) {
    if (!view.length) return say();
    at = (i + view.length) % view.length;
    view.forEach(function (x, k) {
      x.el.setAttribute("aria-selected", k === at);
    });
    var n = 15,
      f = clamp(at - 7, 0, Math.max(0, view.length - n - 1));
    view.forEach(function (x, k) {
      x.el.hidden = k < f || k > f + n;
    });
    say();
    swatches(view[at]);
  }
  function find() {
    var q = I.value.trim().toLowerCase(),
      was = view[at];
    view = ALL.filter(function (x) {
      return !q || fuzzy(q, x.n);
    });
    ALL.forEach(function (x) {
      x.el.hidden = view.indexOf(x) < 0;
    });
    pick(Math.max(0, view.indexOf(was)));
  }
  ALL.forEach(function (x) {
    row.append(slat(x));
  });
  theme.on(function () {
    if (!S.colors) swatches(view[at]);
  });
  mark2();
  pick(Math.max(0, view.indexOf(cur(used))));
  I.addEventListener("input", find);
  use.addEventListener("click", function () {
    apply(view[at]);
  });
  row.addEventListener(
    "wheel",
    function (e) {
      e.preventDefault();
      var d = e.deltaY || e.deltaX;
      if (Math.abs(d) > 1) pick(clamp(at + (d > 0 ? 1 : -1), 0, view.length - 1));
    },
    { passive: false },
  );
  I.addEventListener("keydown", function (e) {
    var k = e.key,
      bare = !I.value;
    if (e.ctrlKey && k === "r") random();
    else if (k === "ArrowRight" || k === "ArrowDown" || (e.ctrlKey && k === "l")) pick(at + 1);
    else if (k === "ArrowLeft" || k === "ArrowUp" || (e.ctrlKey && k === "h")) pick(at - 1);
    else if (k === "Tab") pick(at + (e.shiftKey ? -1 : 1));
    else if (k === "Home" && bare) pick(0);
    else if (k === "End" && bare) pick(view.length - 1);
    else if (k === "Enter") {
      if (view[at]) apply(view[at], e.shiftKey);
    } else return;
    e.preventDefault();
  });
  return {
    ready: function () {
      I.value = "";
      find();
      pick(Math.max(0, view.indexOf(cur(used))));
      I.focus({ preventScroll: true });
    },
    random: random,
    used: function () {
      return cur(used);
    },
    pick: function (k) {
      pick(view.indexOf(cur(k)));
    },
    colors: function (v) {
      tc.set(v);
      S.colors = v;
      colors(cur(used));
    },
    inks: function () {
      return cur(used).pic ? inksOf(picture(used, 568, 320)) : null;
    },
  };
}

/* ── the same colors for other programs. Values, then the text of the file each of them reads ── */
var PROG = {
  gtk: ["gtk", "~/.config/gtk-4.0/gtk.css", "when a program opens"],
  qt: ["qt", "~/.config/qt6ct/colors/hyprshell.conf", "when a program opens"],
  kitty: ["kitty", "~/.config/kitty/hyprshell.conf", "at once"],
  vscode: ["vs code", "settings.json, only the colors", "at once"],
};
var APPS2 = { gtk: true, qt: true, kitty: true, vscode: true, dark: true };
function appColors() {
  var T = function (n) {
      return token(n).toUpperCase();
    },
    night = TH.mode === "night",
    dark = APPS2.dark || night,
    p = {
      night: night,
      dark: dark,
      ground: T("ground"),
      plate: T("plate"),
      hi: T("plate-hi"),
      slit: T("slit"),
      ink: T("ink"),
      ink2: T("ink-2"),
      accent: T("accent"),
      fill: T("accent-fill"),
      on: T("on-accent"),
      s2: T("swirl-2"),
      s3: T("swirl-3"),
      red: T("red"),
      onRed: T("on-red"),
    };
  /* terminal and editor: the well, day and night, unless they follow */
  p.bg = dark ? T("well") : p.plate;
  p.fg = dark ? T("on-well") : p.ink;
  p.fg2 = dark ? T("on-well-2") : p.ink2;
  p.bg2 = mix(p.bg, p.fg, 0.07);
  p.line = mix(p.bg, p.fg, 0.16);
  var on = [p.bg, p.bg2],
    r = function (c, n) {
      return readable(c, on, n || 4.5);
    },
    A = hsl(p.fill),
    C = hsl(p.s2),
    Y = hsl(p.s3),
    gap = ((C[0] - A[0] + 540) % 360) - 180,
    blue = fromHsl(A[0] + gap / 2, 0.8, 0.6),
    l = dark ? 0.62 : 0.4;
  p.acc = r(p.fill);
  p.term = [
    mix(p.bg, p.fg, 0.2),
    fromHsl(352, 0.82, l),
    fromHsl(145, 0.6, l),
    p.s3,
    blue,
    p.fill,
    p.s2,
    p.fg2,
  ].map(function (c, i) {
    return i && i < 7 ? r(c) : c;
  });
  p.term = p.term.concat(
    p.term.map(function (c, i) {
      return i === 0 ? mix(p.bg, p.fg, 0.42) : i === 7 ? p.fg : r(mix(c, p.fg, 0.3));
    }),
  );
  p.sel = mix(p.bg, p.fill, 0.42);
  p.code = { word: r(p.fill, 5), name: r(p.s2, 5), text: r(p.s3, 5), note: r(p.fg2, 4.5) };
  return p;
}
function appFile(k) {
  var p = appColors(),
    L = function (o, f) {
      return Object.keys(o)
        .map(function (n) {
          return f(n, o[n]);
        })
        .join("\n");
    };
  if (k === "gtk") {
    var g = {};
    [
      ["window", p.ground, p.ink],
      ["view", p.hi, p.ink],
      ["headerbar", p.plate, p.ink],
      ["sidebar", p.plate, p.ink],
      ["card", p.plate, p.ink],
      ["dialog", p.plate, p.ink],
      ["popover", p.plate, p.ink],
      ["accent", p.fill, p.on],
      ["destructive", p.red, p.onRed],
    ].forEach(function (x) {
      g[x[0] + "-bg-color"] = x[1];
      g[x[0] + "-fg-color"] = x[2];
    });
    g["accent-color"] = p.accent;
    return (
      "/* gtk 4. gtk 3 gets the same names with @define-color */\n:root {\n" +
      L(g, function (n, v) {
        return "  --" + n + ": " + v + ";";
      }) +
      "\n}\n"
    );
  }
  if (k === "qt") {
    var q = [
        p.ink,
        p.plate,
        p.hi,
        p.plate,
        p.slit,
        p.slit,
        p.ink,
        p.on,
        p.ink,
        p.hi,
        p.ground,
        p.slit,
        p.fill,
        p.on,
        p.accent,
        p.accent,
        p.plate,
        p.plate,
        p.plate,
        p.ink,
        p.ink2,
        p.accent,
      ],
      h = function (a) {
        return a
          .map(function (c) {
            return "#ff" + c.slice(1).toLowerCase();
          })
          .join(", ");
      },
      off = q.map(function (c, i) {
        return i === 0 || i === 6 || i === 8 ? p.ink2 : i === 12 ? p.slit : c;
      });
    return (
      "[ColorScheme]\nactive_colors=" +
      h(q) +
      "\ninactive_colors=" +
      h(q) +
      "\ndisabled_colors=" +
      h(off) +
      "\n"
    );
  }
  if (k === "kitty") {
    var c = {
      foreground: p.fg,
      background: p.bg,
      cursor: p.acc,
      selection_foreground: p.fg,
      selection_background: p.sel,
      url_color: p.code.name,
      active_border_color: p.fill,
      inactive_border_color: p.line,
      active_tab_background: p.fill,
      active_tab_foreground: p.on,
      inactive_tab_background: p.bg2,
      inactive_tab_foreground: p.fg2,
    };
    p.term.forEach(function (v, i) {
      c["color" + i] = v;
    });
    return (
      L(c, function (n, v) {
        return n + " " + v.toLowerCase();
      }) + "\n"
    );
  }
  var v = {
    "editor.background": p.bg,
    "editor.foreground": p.fg,
    "editor.lineHighlightBackground": p.bg2,
    "editor.selectionBackground": p.sel,
    "editorCursor.foreground": p.acc,
    "editorLineNumber.foreground": p.fg2,
    "sideBar.background": p.bg2,
    "sideBar.foreground": p.fg,
    "activityBar.background": p.bg2,
    "activityBar.foreground": p.fg,
    "titleBar.activeBackground": p.bg2,
    "tab.activeBackground": p.bg,
    "tab.inactiveBackground": p.bg2,
    "tab.activeBorderTop": p.fill,
    "statusBar.background": p.fill,
    "statusBar.foreground": p.on,
    "button.background": p.fill,
    "button.foreground": p.on,
    "badge.background": p.s2,
    "badge.foreground": onColor(p.s2),
    "list.activeSelectionBackground": p.sel,
    focusBorder: p.acc,
    "terminal.background": p.bg,
  };
  ["Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White"].forEach(function (n, i) {
    v["terminal.ansi" + n] = p.term[i];
    v["terminal.ansiBright" + n] = p.term[i + 8];
  });
  return (
    JSON.stringify(
      {
        "workbench.colorCustomizations": v,
        "editor.tokenColorCustomizations": {
          keywords: p.code.word,
          functions: p.code.name,
          types: p.code.name,
          strings: p.code.text,
          numbers: p.code.text,
          comments: p.code.note,
        },
      },
      null,
      2,
    ) + "\n"
  );
}
/* the little menu that chooses who follows */
function programs(body, changed) {
  Object.keys(PROG).forEach(function (k) {
    var t = toggle(PROG[k][0], {
      on: APPS2[k],
      state: PROG[k][2],
      onChange: function (v) {
        APPS2[k] = v;
        done();
      },
    });
    t.style.setProperty("grid-template-columns", "84px 1fr", "important");
    body.append(t);
  });
  var d = toggle("editors stay dark", {
    on: APPS2.dark,
    onChange: function (v) {
      APPS2.dark = v;
      done();
    },
  });
  d.classList.add("hs-gap");
  body.append(
    d,
    el("div", "hs-small hs-2 hs-unit hs-lab", "kitty and vs code keep their dark ground by day."),
  );
  function done() {
    applyTheme();
    changed && changed();
  }
}
/* four programs in their own shape and our colors, to judge a palette by */
function appWindows(host) {
  host.classList.add("hs-aw");
  function draw() {
    var p = appColors(),
      P = PROG,
      sp = function (c, t) {
        return '<span style="color:' + c + '">' + t + "</span>";
      },
      dt = function (c) {
        return '<i style="background:' + c + '"></i>';
      },
      C = p.code,
      off = {
        night: 0,
        ground: "#FAFAFB",
        plate: "#EBEBED",
        hi: "#FFFFFF",
        slit: "#D5D5D8",
        ink: "#2E2E33",
        ink2: "#75757C",
        accent: "#0461BE",
        fill: "#3584E4",
        on: "#FFFFFF",
      };
    var G = APPS2.gtk ? p : off,
      Q = APPS2.qt ? p : off,
      K = APPS2.kitty
        ? p
        : Object.assign({}, p, {
            bg: "#000000",
            fg: "#DDDDDD",
            fg2: "#999999",
            acc: "#DDDDDD",
            term: [
              "#000",
              "#CC0403",
              "#19CB00",
              "#CECB00",
              "#0D73CC",
              "#CB1ED1",
              "#0DCDCD",
              "#DDDDDD",
              "#767676",
              "#F2201F",
              "#23FD00",
              "#FFFD00",
              "#1A8FFF",
              "#FD28FF",
              "#14FFFF",
              "#FFFFFF",
            ],
          }),
      E = APPS2.vscode
        ? p
        : Object.assign({}, p, {
            bg: "#1F1F1F",
            bg2: "#181818",
            fg: "#CCCCCC",
            fg2: "#8C8C8C",
            fill: "#0078D4",
            on: "#FFFFFF",
            line: "#2B2B2B",
          });
    if (!APPS2.vscode) C = { word: "#569CD6", name: "#DCDCAA", text: "#CE9178", note: "#6A9955" };
    var ga = "background:" + G.fill + ";color:" + G.on;
    host.innerHTML =
      '<figure><div class="gtk" style="background:' +
      G.hi +
      ";color:" +
      G.ink +
      '"><aside style="background:' +
      G.plate +
      '"><b>files</b><span>home</span><span style="background:' +
      mix(G.plate, G.ink, 0.12) +
      '">pictures</span><span>videos</span><span>downloads</span></aside><main><header><b>pictures</b><em style="' +
      ga +
      '">new folder</em></header><div class="g">' +
      ["walls", "snips", "scans", "phone", "2026", "misc"]
        .map(function (n, i) {
          return (
            "<div" +
            (i === 1 ? ' style="background:' + mix(G.hi, G.fill, 0.22) + '"' : "") +
            '><i style="background:' +
            G.fill +
            '"></i>' +
            n +
            "</div>"
          );
        })
        .join("") +
      "</div></main></div>" +
      cap("gtk") +
      "</figure>" +
      '<figure><div class="qt" style="background:' +
      Q.ground +
      ";color:" +
      Q.ink +
      '"><header style="background:' +
      Q.plate +
      '">file &nbsp; edit &nbsp; view &nbsp; help</header><div class="b">' +
      ["add", "pause", "remove"]
        .map(function (n) {
          return '<em style="background:' + Q.plate + ";border-color:" + Q.slit + '">' + n + "</em>";
        })
        .join("") +
      '</div><table style="background:' +
      Q.hi +
      '">' +
      [
        ["debian-13.iso", 1],
        ["arch-2026.12.iso", 0.62],
        ["blender-5.tar.xz", 0.31],
        ["stellarium.zip", 0.08],
      ]
        .map(function (r, i) {
          return (
            '<tr style="' +
            (i === 1 ? "background:" + Q.fill + ";color:" + Q.on : i % 2 ? "background:" + Q.plate : "") +
            '"><td>' +
            r[0] +
            '</td><td><u style="background:' +
            (i === 1 ? "rgb(255 255 255 / .3)" : Q.slit) +
            '"><s style="width:' +
            r[1] * 100 +
            "%;background:" +
            (i === 1 ? Q.on : Q.accent) +
            '"></s></u></td><td>' +
            pct(r[1]) +
            "</td></tr>"
          );
        })
        .join("") +
      '</table><footer style="color:' +
      Q.ink2 +
      '">4 files, 11.2 MB/s</footer></div>' +
      cap("qt") +
      "</figure>" +
      '<figure><div class="tty" style="background:' +
      K.bg +
      ";color:" +
      K.fg +
      ";border-color:" +
      (APPS2.kitty ? p.fill : "#00FF00") +
      '">' +
      sp(K.term[5], "~/dev/hyprshell") +
      " " +
      sp(K.term[2], "main") +
      "<br>$ cargo build<br>" +
      sp(K.term[10], "&nbsp; Compiling") +
      " hyprshell v0.3.0<br>" +
      sp(K.term[3], "warning") +
      ": unused variable `edge`<br>" +
      sp(K.term[4], "&nbsp;--&gt;") +
      " src/bar.rs:214:9<br>" +
      sp(K.term[1], "error") +
      ": 1 missing match arm<br>$ ls<br>" +
      sp(K.term[4], "assets&nbsp; src&nbsp; target") +
      "&nbsp; Cargo.toml&nbsp; " +
      sp(K.term[6], "theme -&gt;") +
      "<br>$ " +
      '<span style="background:' +
      K.acc +
      '">&nbsp;</span><div class="p">' +
      K.term.map(dt).join("") +
      "</div></div>" +
      cap("kitty") +
      "</figure>" +
      '<figure><div class="code" style="background:' +
      E.bg +
      ";color:" +
      E.fg +
      '"><aside style="background:' +
      E.bg2 +
      '"><b>src</b><span style="background:' +
      mix(E.bg2, E.fg, 0.14) +
      '">bar.rs</span><span>dock.rs</span><span>swirl.rs</span><span>theme.rs</span></aside><main><header style="background:' +
      E.bg2 +
      '"><b style="background:' +
      E.bg +
      ";border-color:" +
      E.fill +
      '">bar.rs</b><span style="color:' +
      E.fg2 +
      '">theme.rs</span></header><pre>' +
      [
        sp(C.note, "// cells stand still"),
        sp(C.word, "pub fn") + " " + sp(C.name, "bar") + "(s: &amp;" + sp(C.name, "State") + ") {",
        "&nbsp; " + sp(C.word, "let") + " h = " + sp(C.text, "32") + ";",
        "&nbsp; row![",
        "&nbsp; &nbsp; " + sp(C.name, "title") + "(" + sp(C.text, '"kitty"') + "),",
        "&nbsp; &nbsp; " + sp(C.name, "swirl") + "(s.seed),",
        "&nbsp; ]",
        "}",
      ]
        .map(function (x, i) {
          return '<span style="color:' + E.fg2 + '">' + (i + 1) + "</span>  " + x;
        })
        .join("\n") +
      '</pre></main><footer style="background:' +
      E.fill +
      ";color:" +
      E.on +
      '">main &nbsp; 0 errors</footer></div>' +
      cap("vscode") +
      "</figure>";
    function cap(k) {
      return (
        '<figcaption><span class="hs-head">' +
        P[k][0] +
        '</span><span class="hs-small hs-2">' +
        (APPS2[k] ? "changes " + P[k][2] : "keeps its own colors") +
        "</span></figcaption>"
      );
    }
  }
  theme.on(function () {
    if (host._was && !host.isConnected) return false;
    host._was = host.isConnected;
    draw();
  });
  draw();
  return { draw: draw };
}

/* rounds: dots that join as they are done */
function rounds(T) {
  var n = T.step >> 1,
    s = "",
    rest = T.step % 2;
  for (var i = 0; i < 4; i++) {
    var x = 8 + i * 26,
      done = i < n || (i === n && (rest || T.over));
    if (i < 3)
      s +=
        '<path class="' +
        (i < n ? "on" : "") +
        '" d="M' +
        x +
        " 2Q" +
        (x + 13) +
        " 7 " +
        (x + 26) +
        " 2V14Q" +
        (x + 13) +
        " 9 " +
        x +
        ' 14Z"/>';
    s +=
      '<circle class="' +
      (done ? "on" : i === n ? "now" : "") +
      '" cx="' +
      x +
      '" cy="8" r="' +
      (!done && i === n ? 5 : 6) +
      '"/>';
  }
  return (
    '<svg class="hs-rounds" width="94" height="16" viewBox="0 0 94 16" aria-hidden="true">' + s + "</svg>"
  );
}
function lapText(ms) {
  var t = Math.floor(ms / 100);
  return two(Math.floor(t / 600)) + ":" + two(Math.floor(t / 10) % 60) + "." + (t % 10);
}
