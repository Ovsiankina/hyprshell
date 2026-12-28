  /* ── vitals: one row of equal square cells ── */
  var LOADED = function (V) {
    return [
      ["temperature", Math.round(V.ct) + " °C"],
      ["threads busy", V.thr + " of 16"],
      ["clock", V.ghz.toFixed(1) + " GHz"],
      ["busiest", V.top + ", " + V.topPct + "%"],
      ["memory", V.mem.toFixed(1) + " of 32 GB"],
      ["swap", V.swap.toFixed(1) + " of 8 GB"],
    ];
  };
  var VDEF = {
    cpu: {
      m: "load",
      v: function (V) {
        return V.cpu;
      },
      where: "all 16 threads",
      s: LOADED,
    },
    gpu: {
      m: "load",
      v: function (V) {
        return V.gpu;
      },
      where: "RTX 5070",
      s: function (V) {
        return [
          ["temperature", Math.round(V.gt) + " °C"],
          ["vram", V.vram.toFixed(1) + " of 12 GB"],
          ["power", Math.round(V.watt) + " W"],
        ];
      },
    },
    temp: {
      m: "load",
      v: function (V) {
        return V.ct / 100;
      },
      t: function (V) {
        return Math.round(V.ct) + "°";
      },
      where: "cpu package",
      s: function (V) {
        return [
          ["cpu", Math.round(V.ct) + " °C"],
          ["gpu", Math.round(V.gt) + " °C"],
        ];
      },
    },
    bat: {
      m: "battery",
      v: function (V) {
        return V.batt;
      },
      where: "bat0, discharging",
      s: function (V) {
        return [
          ["time left", V.left],
          ["draw", V.draw + " W"],
          ["health", "91%"],
        ];
      },
    },
  };
  function vitals(host, V, o) {
    o = o || {};
    var pops = o.pops || host,
      frame = o.bar || host;
    host.classList.add("hs-vits");
    (o.show || ["cpu", "gpu", "bat"]).forEach(function (k) {
      var D = VDEF[k],
        b = el("button", "hs-cell hs-vit", "<span>" + k + "</span><b></b>"),
        cv = el("canvas"),
        pop = el("div");
      host.append(b);
      if (o.plain && o.plain.indexOf(k) >= 0) b.classList.add("plain");
      else
        (b.append(cv),
          trace(cv, {
            mode: D.m,
            value: function () {
              return D.v(V);
            },
            cols: 15,
            rows: 6,
            pitch: 3,
          }));
      pop.setAttribute("role", "status");
      pop.innerHTML =
        '<div style="display:flex;justify-content:space-between;align-items:baseline;gap:24px"><span class="hs-title">' +
        k +
        '</span><span class="hs-small hs-2">' +
        D.where +
        '</span></div><canvas style="margin-top:8px"></canvas><dl class="hs-stats hs-small"></dl>';
      pops.append(pop);
      trace(pop.querySelector("canvas"), {
        mode: D.m,
        value: function () {
          return D.v(V);
        },
        cols: 32,
        rows: 9,
        pitch: 7,
      });
      function upd() {
        var v = D.v(V),
          t = D.t ? D.t(V) : pct(v);
        b.querySelector("b").textContent = t;
        b.dataset.level = levelOf(D.m, v);
        b.setAttribute("aria-label", k + " " + t + ", " + b.dataset.level);
        if (!pop.hidden) stats();
      }
      function stats() {
        pop.querySelector("dl").innerHTML = D.s(V)
          .map(function (r) {
            return "<dt>" + r[0] + "</dt><dd>" + esc(r[1]) + "</dd>";
          })
          .join("");
      }
      readout(b, pop, frame, { fill: stats });
      upd();
      setInterval(upd, 1000);
    });
  }
  function workspaces(host, o) {
    o = Object.assign({ active: 1, occupied: [] }, o);
    o.count = o.count || 8;
    var a = o.active;
    host.classList.add("hs-ws", "hs-cell");
    for (var i = 1; i <= o.count; i++)
      (function (i) {
        var b = el("button", "", "<span>" + i + "</span>");
        b.addEventListener("click", function () {
          pick(i);
        });
        host.append(b);
      })(i);
    function pick(n, quiet) {
      a = n;
      [].forEach.call(host.children, function (b, k) {
        var w = k + 1,
          has = o.occupied.indexOf(w) >= 0;
        b.className = has ? "has" + (o.occupied.indexOf(w + 1) >= 0 ? " join" : "") : "";
        if (w === a) b.setAttribute("aria-current", "true");
        else b.removeAttribute("aria-current");
        b.setAttribute("aria-label", "workspace " + w + (has ? ", has windows" : ", empty"));
      });
      if (!quiet) o.onChange && o.onChange(a);
    }
    pick(a, true);
    return { pick: pick };
  }

  /* ── side panels ── */
  function side(host, which, title, o, seed) {
    host.classList.add("hs-side", "hs-side--" + which);
    var top = el("div", "hs-top"),
      strip = el("canvas", "hs-strip"),
      notch = el(
        "div",
        "hs-notch",
        '<span class="hs-title">' + title + '</span><span class="hs-grow"></span>',
      ),
      col = el("div", "hs-col"),
      cc = el("canvas"),
      body = el("div", "hs-body");
    col.append(cc);
    top.append(strip);
    var ct = {
      "ask menu": ["rake", "ends"],
      "control menu": ["slash", "two"],
      "color menu": ["arrow", "tally"],
    }[title] || ["two", "slash"];
    cut(strip, ct[0], which === "right" ? "left" : "right");
    cut(cc, ct[1], "down");
    if (o.onClose) notch.append(cross("close " + title, o.onClose));
    host.append(el("div", "hs-ground"), top, notch, col, el("div", "hs-frame"), body);
    var s = { screen: o.root, panel: host, eye: [which === "left" ? 0.3 : 0.7, 0.12], seed: seed };
    swirl(strip, s);
    swirl(cc, s);
    return body;
  }
  function plates(body, list) {
    list.forEach(function (p, i) {
      p.style.setProperty("--i", i);
      body.append(p);
    });
    requestAnimationFrame(function () {
      if (body.offsetWidth) moshAll(body.parentElement, 200);
    });
  }
  function plate(cls) {
    var p = el("div", "hs-plate hs-plate--l" + (cls ? " " + cls : ""));
    for (var i = 1; i < arguments.length; i++) p.append(arguments[i]);
    return p;
  }
  var NOTES = [
    {
      app: "zen browser",
      time: "now",
      title: "tab still playing audio",
      body: "a muted tab has started making sound.",
    },
    {
      app: "kitty",
      time: "15:58",
      title: "build failed",
      body: "hyprshell: 2 errors in bar.rs",
      urgent: true,
      action: "open log",
    },
    { app: "discord", time: "15:52", title: "general", body: "the new build is up, can you try it?" },
    { app: "discord", time: "15:50", title: "general", body: "one more minute" },
    { app: "discord", time: "15:31", title: "off topic", body: "who took the good chair" },
    { app: "transmission", time: "15:41", title: "download finished", body: "debian-13.iso, 628 MB" },
    { app: "backup", time: "yesterday 22:10", title: "backup finished", body: "214 GB, 3 min 40 s" },
  ];
  var MODES = { "per panel": "panel", "per screen": "screen", still: "still" };
  function nightRow() {
    var t = toggle("night mode", {
      on: theme.mode === "night",
      onChange: function (v) {
        theme.setMode(v ? "night" : "day");
      },
    });
    theme.on(function () {
      t.set(theme.mode === "night");
    });
    return t;
  }
  /* a control button: one height, width by its words. on fills it. more opens its little menu. */
  function tile(label, o) {
    var b = el("div", "hs-btn"),
      m = el("button", "", (o.icon ? icon(o.icon) : "") + "<span><b>" + esc(label) + "</b></span>"),
      t = m.lastChild,
      st = null,
      on = !!o.on;
    b.append(m);
    if (o.state != null) {
      st = el("i");
      t.append(st);
    }
    if (o.extra) {
      t.append(o.extra);
    }
    if (o.menu) {
      var x = el("button", "more", icon("next"));
      x.setAttribute("aria-label", label + " menu");
      x.setAttribute("aria-haspopup", "dialog");
      x.addEventListener("click", o.menu);
      b.append(x);
      b.addEventListener("contextmenu", function (e) {
        e.preventDefault();
        o.menu();
      });
    }
    b.set = function (v) {
      on = !!v;
      b.toggleAttribute("data-on", on);
      if (o.onChange) m.setAttribute("aria-pressed", on);
    };
    b.state = function (s) {
      if (st) st.textContent = s;
    };
    b.set(on);
    if (st) b.state(o.state);
    m.addEventListener("click", function () {
      if (o.onChange) {
        b.set(!on);
        o.onChange(on, b);
      } else if (o.act) o.act(b);
    });
    return b;
  }
  /* little menu: a plate that slides out from behind the swirl column, over the panel */
  function subMenus(host) {
    var dim = el("div", "hs-subdim"),
      box = el(
        "section",
        "hs-sub hs-plate hs-plate--" + (host.classList.contains("hs-side--left") ? "r" : "l"),
      ),
      cur = null;
    dim.hidden = box.hidden = true;
    box.setAttribute("role", "dialog");
    host.append(dim, box);
    dim.addEventListener("click", close);
    function close() {
      if (!cur) return false;
      cur = null;
      show(box, false);
      show(dim, false);
      return true;
    }
    function open(title, build, scan) {
      box.innerHTML = "";
      var h = el("header", "hs-unit", '<span class="hs-title">' + title + "</span>"),
        body = el("div"),
        f = el("footer"),
        done = el("button", "hs-menu-sm", "done"),
        sc = scan && el("div", "hs-scan");
      h.append(cross("close " + title, close));
      box.setAttribute("aria-label", title);
      done.addEventListener("click", close);
      box.append(h);
      if (sc) {
        box.append(sc);
        var go = function () {
            sc.classList.remove("on");
            void sc.offsetWidth;
            sc.classList.add("on");
            clearTimeout(sc._t);
            sc._t = setTimeout(function () {
              sc.classList.remove("on");
            }, 6000);
          },
          again = el("button", "hs-menu-sm", "scan");
        again.addEventListener("click", go);
        f.append(again);
        go();
      }
      box.append(body, f);
      f.append(done);
      build(body);
      cur = title;
      show(dim, true);
      show(box, true);
    }
    /* rows that open to their actions; one at a time */
    function devices(body, list, verbs, changed) {
      var w = el("div", "hs-devs");
      body.append(w);
      list.forEach(function (d) {
        var r = el("div", "hs-dev"),
          b = el("button", "", "<span><b>" + esc(d.n) + "</b><i></i></span>" + icon("down")),
          a = el("div", "hs-acts"),
          go = el("button", "hs-menu-sm"),
          no = el("button", "hs-menu-sm", "forget");
        a.hidden = true;
        b.setAttribute("aria-expanded", "false");
        a.append(go);
        if (d.known) a.append(no);
        r.append(b, a);
        w.append(r);
        function p() {
          b.querySelector("i").className = d.busy ? "hs-quiet-sm" : "";
          b.querySelector("i").textContent = d.busy
            ? "connecting"
            : d.on
              ? verbs.on + (d.x ? ", " + d.x : "")
              : d.known
                ? verbs.known
                : d.x || "";
          r.toggleAttribute("data-on", !!d.on);
          go.textContent = d.on ? "disconnect" : "connect";
        }
        d.p = p;
        p();
        b.addEventListener("click", function () {
          var o = a.hidden;
          [].forEach.call(w.children, function (q) {
            q.lastChild.hidden = true;
            q.firstChild.setAttribute("aria-expanded", "false");
          });
          a.hidden = !o;
          b.setAttribute("aria-expanded", o);
        });
        go.addEventListener("click", function () {
          if (d.on) {
            d.on = false;
            p();
            return changed();
          }
          d.busy = true;
          p();
          setTimeout(function () {
            if (verbs.single)
              list.forEach(function (q) {
                if (q !== d) {
                  q.on = false;
                  q.p();
                }
              });
            d.busy = false;
            d.on = d.known = true;
            p();
            changed();
          }, 900);
        });
        no.addEventListener("click", function () {
          list.splice(list.indexOf(d), 1);
          r.remove();
          changed();
        });
      });
    }
    function pick(body, title, list, get, put) {
      var h = el("div", "hs-unit hs-head hs-lab", title),
        w = el("div", "hs-devs");
      if (title) body.append(h);
      body.append(w);
      list.forEach(function (n) {
        var x = Array.isArray(n) ? n[1] : "";
        n = Array.isArray(n) ? n[0] : n;
        var r = el("div", "hs-dev"),
          b = el(
            "button",
            "",
            "<span><b>" + esc(n) + "</b>" + (x ? "<i>" + esc(x) + "</i>" : "") + "</span>",
          );
        r.append(b);
        w.append(r);
        b.addEventListener("click", function () {
          put(n);
          p();
        });
        r.n = n;
      });
      function p() {
        [].forEach.call(w.children, function (r) {
          var on = r.n === get();
          r.toggleAttribute("data-on", on);
          r.firstChild.setAttribute("aria-pressed", on);
        });
      }
      p();
    }
    return { open: open, close: close, devices: devices, pick: pick };
  }
  /* ── calendar, to do, timer ── */
  function agenda(o) {
    o = o || {};
    var P = plate("hs-gap hs-agenda"),
      tabs = el("div", "hs-atabs"),
      body = el("div", "hs-abody"),
      at = o.open === undefined ? "days" : o.open,
      off = 0,
      B = {},
      todo = [
        { t: "fix the two errors in bar.rs", d: 0 },
        { t: "call the dentist", d: 0 },
        { t: "sync the anki decks", d: 1 },
      ];
    P.append(tabs, body);
    /* a second press on the open one folds it, and leaves the room to the notifications */
    ["days", "to do", "timer"].forEach(function (n) {
      var b = el("button", "hs-menu-sm", n);
      b.addEventListener("click", function () {
        at = at === n ? null : n;
        draw();
        o.onFold && o.onFold(!at);
      });
      B[n] = b;
      tabs.append(b);
    });
    function nav(n, label, f) {
      var b = el("button", "hs-x", icon(n));
      b.setAttribute("aria-label", label);
      b.addEventListener("click", f);
      return b;
    }
    function cal() {
      var now = new Date(),
        m = new Date(now.getFullYear(), now.getMonth() + off, 1),
        h = el("div", "hs-unit hs-mon"),
        t = el("button", "hs-head", MON[m.getMonth()] + " " + m.getFullYear());
      t.setAttribute("aria-label", "back to today");
      t.addEventListener("click", function () {
        off = 0;
        draw();
      });
      h.append(
        t,
        nav("prev", "previous month", function () {
          off--;
          draw();
        }),
        nav("next", "next month", function () {
          off++;
          draw();
        }),
      );
      body.append(h);
      var g = el("div", "hs-cal"),
        d = new Date(m);
      g.setAttribute("role", "grid");
      g.append(
        el(
          "div",
          "hs-wk hs-2",
          ["mo", "tu", "we", "th", "fr", "sa", "su"]
            .map(function (x) {
              return "<span>" + x + "</span>";
            })
            .join(""),
        ),
      );
      d.setDate(1 - ((d.getDay() + 6) % 7));
      for (var w = 0; w < 6; w++) {
        var s = "";
        for (var i = 0; i < 7; i++) {
          var today = d.toDateString() === now.toDateString();
          s +=
            "<span" +
            (today
              ? ' class="now" aria-current="date"'
              : d.getMonth() !== m.getMonth()
                ? ' class="out"'
                : "") +
            ">" +
            d.getDate() +
            "</span>";
          d.setDate(d.getDate() + 1);
        }
        g.append(el("div", "hs-wk", s));
      }
      body.append(g);
    }
    function list() {
      var w = el("div", "hs-todo"),
        f = el("form", "hs-unit hs-mon"),
        i = el("input", "hs-in"),
        s = el("button", "hs-menu-sm", "add");
      i.placeholder = "new task";
      i.setAttribute("aria-label", "new task");
      s.type = "submit";
      s.hidden = true;
      i.addEventListener("input", function () {
        s.hidden = !i.value.trim();
      });
      f.append(i, s);
      f.addEventListener("submit", function (e) {
        e.preventDefault();
        if (i.value.trim()) {
          todo.unshift({ t: i.value.trim(), d: 0 });
          draw();
          body.querySelector("input").focus({ preventScroll: true });
        }
      });
      body.append(f, w);
      todo.forEach(function (x) {
        var r = el("div", "hs-unit hs-task"),
          b = el("button", "", LINK + "<span></span>");
        b.lastChild.textContent = x.t;
        b.setAttribute("aria-pressed", !!x.d);
        b.addEventListener("click", function () {
          x.d = !x.d;
          b.setAttribute("aria-pressed", !!x.d);
        });
        r.append(
          b,
          cross("remove " + x.t, function () {
            todo.splice(todo.indexOf(x), 1);
            draw();
          }),
        );
        w.append(r);
      });
    }
    function timer() {
      body.append(timerView({ pace: true }));
    }
    function draw() {
      Object.keys(B).forEach(function (k) {
        B[k].classList.toggle("hs-sel", k === at);
        B[k].setAttribute("aria-pressed", k === at);
      });
      body.innerHTML = "";
      body.hidden = !at;
      P.classList.toggle("folded", !at);
      if (at) ({ days: cal, "to do": list, timer: timer })[at]();
    }
    draw();
    P.show = function (n) {
      at = n;
      draw();
      o.onFold && o.onFold(!at);
    };
    P.isFolded = function () {
      return !at;
    };
    return P;
  }
  function controlPanel(host, o) {
    o = o || {};
    var notes = (o.notes || NOTES).slice(),
      body = side(host, "right", "control menu", o, 47),
      subs,
      V = o.vitals || { batt: 0.36, left: "1 h 15 min" };
    var lt = slider("light", {
        value: 0.7,
        w: 194,
        onChange: function (v) {
          lv.light = v;
        },
      }),
      vo = slider("volume", {
        value: 0.6,
        w: 194,
        onChange: function (v) {
          lv.volume = v;
        },
      }),
      lv = { light: 0.7, volume: 0.6 };
    var A = plate(
      "",
      vo,
      lt,
      slider("gamma", {
        value: 0.5,
        w: 194,
        steps: 20,
        format: function (v) {
          return (0.5 + v).toFixed(2);
        },
      }),
    );
    var N = [
        { n: "wired connection", on: 1, known: 1, x: "1 Gb/s" },
        { n: "home", known: 1 },
        { n: "home guest", known: 1 },
        { n: "upstairs", x: "needs a password" },
        { n: "cafe downstairs", x: "open" },
      ],
      D = [
        { n: "Xbox Wireless Controller", on: 1, known: 1, x: "70%" },
        { n: "BadKB", known: 1 },
        { n: "WH-1000XM6", known: 1 },
        { n: "living room tv" },
        { n: "printer" },
      ],
      out = "WH-1000XM6",
      inp = "webcam mic",
      warm = 0.34,
      when = "sunset to sunrise";
    function live(L) {
      return L.filter(function (d) {
        return d.on;
      });
    }
    var deg = function () {
      return Math.round((2700 + warm * 2060) / 50) * 50 + " K";
    };
    function netState() {
      var a = live(N)[0];
      net.set(!!a);
      net.state(a ? (a.n === "wired connection" ? "wired" : a.n) : "offline");
    }
    function btState() {
      var a = live(D);
      bt.state(
        !bt.hasAttribute("data-on")
          ? "off"
          : a.length
            ? a.length > 1
              ? a.length + " devices"
              : a[0].n.split(" ")[0]
            : "on",
      );
    }
    var net = tile("internet", {
      icon: "wired",
      state: "wired",
      on: 1,
      onChange: function (v) {
        N[0].on = v;
        if (!v)
          N.forEach(function (d) {
            d.on = 0;
          });
        netState();
      },
      menu: function () {
        subs.open(
          "internet",
          function (b) {
            subs.devices(b, N, { on: "connected", known: "saved", single: 1 }, netState);
          },
          true,
        );
      },
    });
    var bt = tile("bluetooth", {
      icon: "bluetooth",
      state: "Xbox",
      on: 1,
      onChange: btState,
      menu: function () {
        subs.open(
          "bluetooth",
          function (b) {
            subs.devices(b, D, { on: "connected", known: "paired" }, function () {
              if (live(D).length) bt.set(1);
              btState();
            });
          },
          true,
        );
      },
    });
    var au = tile("audio", {
      icon: "speaker",
      state: out,
      on: 1,
      onChange: function (v) {
        au.state(v ? out : "muted");
      },
      menu: function () {
        subs.open("audio", function (b) {
          subs.pick(
            b,
            "output",
            ["WH-1000XM6", "speakers", "hdmi"],
            function () {
              return out;
            },
            function (n) {
              out = n;
              au.set(1);
              au.state(n);
            },
          );
          subs.pick(
            b,
            "input",
            ["webcam mic", "WH-1000XM6 mic"],
            function () {
              return inp;
            },
            function (n) {
              inp = n;
            },
          );
        });
      },
    });
    var nl = tile("night light", {
      icon: "moon",
      state: deg(),
      on: 1,
      onChange: function (v) {
        nl.state(v ? deg() : "off");
      },
      menu: function () {
        subs.open("night light", function (b) {
          b.append(
            slider("warmth", {
              value: warm,
              w: 164,
              steps: 40,
              format: function (v) {
                warm = v;
                return deg();
              },
              onChange: function () {
                nl.set(1);
                nl.state(deg());
              },
            }),
          );
          subs.pick(
            b,
            "when",
            ["sunset to sunrise", "always"],
            function () {
              return when;
            },
            function (n) {
              when = n;
            },
          );
        });
      },
    });
    var nm = tile("night mode", {
      icon: "contrast",
      on: theme.mode === "night",
      onChange: function (v) {
        theme.setMode(v ? "night" : "day");
      },
    });
    theme.on(function () {
      nm.set(theme.mode === "night");
    });
    var wp = tile("wallpaper", {
      state: "slate",
      act: function () {
        o.onWallpaper && o.onWallpaper();
      },
    });
    var ink = el(
        "i",
        "hs-swatches",
        [1, 2, 3, 4]
          .map(function (i) {
            return '<u style="background:var(--swirl-' + i + ')"></u>';
          })
          .join(""),
      ),
      co = tile("colors", {
        extra: ink,
        act: function () {
          o.onColors && o.onColors();
        },
      });
    /* power: a click takes the next profile, the arrow shows what each one gives */
    var PROF = [
        ["saver", "about 2 h 5 min"],
        ["balanced", "about " + V.left],
        ["performance", "about 50 min"],
      ],
      prof = "balanced",
      low = true,
      before = null,
      power = tile("power", {
        icon: "bolt",
        state: prof,
        act: function () {
          setPower(
            PROF[
              (PROF.map(function (p) {
                return p[0];
              }).indexOf(prof) +
                1) %
                3
            ][0],
          );
        },
        menu: function () {
          subs.open("power", function (b) {
            subs.pick(
              b,
              "",
              PROF,
              function () {
                return prof;
              },
              setPower,
            );
            var t = toggle("saver below 20%", {
              on: low,
              onChange: function (v) {
                low = v;
              },
            });
            t.classList.add("hs-gap");
            b.append(t);
          });
        },
      });
    function setPower(n, quiet) {
      prof = n;
      power.state(n);
      power.set(n === "performance");
      o.onPower && o.onPower(n, quiet);
    }
    /* game mode: one switch for everything that costs frames or attention. It puts back what it changed */
    var G = { paint: true, effects: true, quiet: true, bar: false, perf: true, start: "with a game" },
      was = {},
      game = tile("game mode", {
        icon: "pad",
        on: 0,
        onChange: setGame,
        menu: function () {
          subs.open("game mode", function (b) {
            [
              ["paint", "paint stands still"],
              ["effects", "no window effects"],
              ["quiet", "quiet, urgent still comes"],
              ["perf", "performance profile"],
              ["bar", "bar hides"],
            ].forEach(function (r) {
              var t = toggle(r[1], {
                on: G[r[0]],
                onChange: function (v) {
                  G[r[0]] = v;
                },
              });
              t.style.setProperty("grid-template-columns", "1fr 74px", "important");
              b.append(t);
            });
            var c = choice("starts", {
              options: ["with a game", "by hand"],
              index: G.start === "by hand" ? 1 : 0,
              onChange: function (v) {
                G.start = v;
              },
            });
            c.classList.add("hs-gap");
            b.append(c);
          });
        },
      });
    function setGame(v) {
      game.set(v);
      if (v) {
        was = { swirl: SW.mode, hush: hush, prof: prof, bar: hides };
        if (G.paint) swirlMode("still");
        if (G.quiet) {
          hush = true;
          quiet.set(1);
        }
        if (G.perf) setPower("performance", true);
        if (G.bar) setBar(true);
      } else {
        if (G.paint) swirlMode(was.swirl);
        if (G.quiet) {
          hush = was.hush;
          quiet.set(hush);
        }
        if (G.perf) setPower(was.prof, true);
        if (G.bar) setBar(was.bar);
      }
      o.onGame && o.onGame(v, G);
      o.onQuiet && o.onQuiet(hush);
    }
    var F = { on: true, strength: 0.6, always: false },
      fl = tile("anti-flash", {
        icon: "glare",
        on: 1,
        onChange: function (v) {
          F.on = v;
          flash();
        },
        menu: function () {
          subs.open("anti-flash", function (b) {
            b.append(
              slider("strength", {
                value: F.strength,
                w: 164,
                onChange: function (v) {
                  F.strength = v;
                  if (!F.on) {
                    F.on = true;
                    fl.set(1);
                  }
                  flash(true);
                },
              }),
            );
            subs.pick(
              b,
              "when",
              [
                ["night mode", "white windows open dim"],
                ["always", "by day too"],
              ],
              function () {
                return F.always ? "always" : "night mode";
              },
              function (n) {
                F.always = n === "always";
                flash();
              },
            );
          });
        },
      });
    function flash(t) {
      o.onFlash && o.onFlash(F, t);
    }
    var kb = tile("keyboard", {
        icon: "keys",
        act: function () {
          o.onKeyboard && o.onKeyboard();
        },
      }),
      hides = false,
      bb = tile("bar", {
        icon: "dock",
        state: "stays",
        act: function () {
          setBar(!hides);
        },
      });
    function setBar(v) {
      hides = v;
      bb.state(v ? "hides" : "stays");
      o.onBar && o.onBar(v);
    }
    var hush = false,
      quiet = tile("quiet", {
        icon: "quiet",
        onChange: function (v) {
          hush = v;
          o.onQuiet && o.onQuiet(v);
        },
      });
    function line() {
      var r = el("div", "hs-btns");
      r.append.apply(r, arguments);
      return r;
    }
    var nope = function () {};
    var L = plate(
      "hs-gap",
      line(net, bt),
      line(au, nl),
      line(power, nm),
      line(game, fl),
      line(
        quiet,
        tile("awake", { icon: "cup", onChange: nope }),
        tile("mic", { icon: "mic", on: 1, onChange: nope }),
        bb,
      ),
      line(kb, co, wp),
    );
    var head = el("div"),
      cap = el("span"),
      clr = el("button", "hs-menu-sm", "clear");
    head.style.cssText =
      "display:flex;align-items:center;justify-content:space-between;padding:12px 32px 8px 20px;min-height:52px;flex:none";
    clr.style.padding = "0 8px";
    head.append(cap, clr);
    var D2 = plate("hs-notes"),
      foot = el("div"),
      openG = {};
    foot.style.cssText =
      "flex:1 1 0;min-height:0;display:flex;align-items:center;padding:0 0 0 8px;overflow:hidden";
    var spot = el("div");
    foot.append(spot);
    fixture(host, spot, mark("emblem", 118));
    /* one card for each program: the newest in full, the rest behind the arrow. Urgent ones come first */
    function drop(L2) {
      notes = notes.filter(function (n) {
        return L2.indexOf(n) < 0;
      });
      draw();
    }
    function text(n, t) {
      t.append(el("div", "hs-option", esc(n.title)), el("div", "hs-small", esc(n.body)));
      if (n.action) {
        var b = el("button", "hs-menu-sm", esc(n.action));
        b.addEventListener("click", function () {
          o.onAction && o.onAction(n);
        });
        b.style.padding = "3px 0 0";
        t.append(b);
      }
    }
    function draw() {
      D2.innerHTML = "";
      cap.className = notes.length ? "hs-head" : "hs-quiet";
      cap.textContent = notes.length
        ? notes.length + (notes.length > 1 ? " notifications" : " notification")
        : "nothing waiting";
      D2.hidden = clr.hidden = !notes.length;
      var Gs = [];
      notes.forEach(function (n) {
        var g = Gs.filter(function (x) {
          return x.app === n.app;
        })[0];
        if (!g) Gs.push((g = { app: n.app, L: [] }));
        g.L.push(n);
        if (n.urgent) g.u = 1;
      });
      Gs.sort(function (a, b) {
        return (b.u || 0) - (a.u || 0);
      });
      Gs.forEach(function (g) {
        var many = g.L.length > 1,
          open = many && openG[g.app];
        (open ? g.L : g.L.slice(0, 1)).forEach(function (n, i) {
          var a = el("article", "hs-note" + (n.urgent ? " hs-note--urgent" : "") + (i ? " more" : "")),
            t = el("div");
          if (!i) {
            var h = el(
              "div",
              "hs-from",
              '<span class="hs-head">' +
                esc(g.app) +
                "</span>" +
                (many ? '<span class="hs-count">' + g.L.length + "</span>" : "") +
                '<span class="hs-small hs-2">' +
                esc(n.time) +
                "</span>",
            );
            if (many) {
              var x = el("button", "hs-x hs-fold", icon("down"));
              x.setAttribute("aria-label", (open ? "fold " : "show all from ") + g.app);
              x.setAttribute("aria-expanded", !!open);
              x.addEventListener("click", function () {
                openG[g.app] = !open;
                draw();
              });
              h.append(x);
            }
            t.append(h);
          } else t.append(el("div", "hs-small hs-2", esc(n.time)));
          text(n, t);
          a.append(
            t,
            cross("dismiss " + (i || !many || open ? n.title : "all from " + g.app), function () {
              drop(many && !open ? g.L : [n]);
            }),
          );
          D2.append(a);
        });
      });
      o.onCount &&
        o.onCount(
          notes.length,
          notes.some(function (n) {
            return n.urgent;
          }),
        );
    }
    /* a tall screen has room for the days. On a short one the tabs stay folded until you press one */
    var ag = agenda({
      open:
        o.agenda !== undefined
          ? o.agenda
          : (o.root || host).offsetHeight >= 1200 || !(o.root || host).offsetHeight
            ? "days"
            : null,
    });
    clr.addEventListener("click", function () {
      notes = [];
      draw();
    });
    draw();
    plates(body, [A, L, head, D2, foot, ag]);
    subs = subMenus(host);
    return {
      notes: function () {
        return notes;
      },
      push: function (n) {
        notes.unshift(n);
        draw();
      },
      remove: function (n) {
        drop([n]);
      },
      quiet: function () {
        return hush;
      },
      back: function () {
        return subs.close();
      },
      wallpaper: function (n) {
        wp.state(n);
      },
      level: function (k, v) {
        lv[k] = v;
        (k === "light" ? lt : vo).set(v, true);
      },
      get: function (k) {
        return lv[k];
      },
      power: setPower,
      game: setGame,
      inGame: function () {
        return game.hasAttribute("data-on");
      },
      bar: setBar,
      agenda: ag,
      menu: function (n) {
        ({ power: power, "game mode": game, "anti-flash": fl, internet: net })[n]
          .querySelector(".more")
          .click();
      },
      flash: function () {
        return F;
      },
    };
  }

  /* ── notifications as they arrive: top right, hung on a sliver of swirl at the screen edge ── */
  function toasts(host, o) {
    o = Object.assign({ max: 3, life: 6000 }, o);
    host.classList.add("hs-toasts");
    host.setAttribute("aria-live", "polite");
    var up = [],
      queue = [],
      seed = 0;
    function drop(t) {
      if (t.gone) return;
      t.gone = true;
      clearTimeout(t.tm);
      show(t.el, false, {
        done: function () {
          var below = up.slice(up.indexOf(t) + 1).map(function (x) {
            return [x, x.el.offsetTop];
          });
          up.splice(up.indexOf(t), 1);
          t.el.remove();
          if (!RM.matches)
            below.forEach(function (b) {
              b[0].el.animate(
                [{ translate: "0 " + (b[1] - b[0].el.offsetTop) + "px" }, { translate: "0 0" }],
                { duration: 110, easing: "cubic-bezier(.12, .8, .2, 1)" },
              );
            });
          if (queue.length) push(queue.shift());
        },
      });
    }
    function push(n) {
      /* a second one from the same program goes into the card that is already there */
      var same = up.filter(function (t) {
        return !t.gone && t.n.app === n.app && !t.n.critical && !n.critical && !!t.n.urgent === !!n.urgent;
      })[0];
      if (same) {
        same.all.push(n);
        fill(same, n);
        return same;
      }
      /* calm ones wait their turn. An urgent one never waits */
      if (up.length >= o.max && !n.critical && !n.urgent) {
        queue.push(n);
        return {
          drop: function () {
            queue = queue.filter(function (x) {
              return x !== n;
            });
          },
          body: function () {},
        };
      }
      var e = el("article", "hs-toast"),
        b = el("div", "hs-toast-b hs-plate hs-plate--l"),
        c = el("div", "hs-toast-c"),
        cv = el("canvas"),
        t = {
          n: n,
          el: e,
          b: b,
          all: [n],
          drop: function () {
            drop(t);
          },
          body: function (s) {
            t.tx.textContent = s;
          },
        };
      e.hidden = true;
      fill(t, n);
      c.append(cv);
      e.append(b, c);
      host.append(e);
      up.push(t);
      swirl(cv, { screen: o.root, panel: e, eye: [0.8, 0.4], seed: 61 + seed++ * 7, scale: 44 });
      cut(cv, ["two", "slash", "ends", "arrow", "tally"][seed % 5], "down");
      show(e, true);
      return t;
    }
    function fill(t, n) {
      var b = t.b,
        e = t.el;
      t.n = n;
      b.innerHTML = "";
      e.classList.toggle("hs-note--urgent", !!n.urgent);
      e.classList.toggle("hs-note--critical", !!n.critical);
      if (n.urgent || n.critical) e.setAttribute("role", "alert");
      b.append(
        el(
          "div",
          "hs-from hs-unit",
          '<span class="hs-head">' +
            esc(n.app) +
            "</span>" +
            (t.all.length > 1 ? '<span class="hs-count">' + t.all.length + "</span>" : "") +
            '<span class="hs-quiet-sm">' +
            esc(n.time || "now") +
            "</span>",
        ),
      );
      var h = el("button", "hs-option hs-unit", esc(n.title));
      h.addEventListener("click", function () {
        t.all.forEach(function (x) {
          o.onOpen && o.onOpen(x);
        });
        drop(t);
      });
      b.append(h);
      if (n.extra) b.append(n.extra);
      t.tx = el("div", "hs-small hs-unit hs-tbody", esc(n.body || ""));
      if (n.body) b.append(t.tx);
      var acts = n.actions || (n.action ? [n.action] : []);
      if (acts.length) {
        var r = el("div", "hs-toast-a");
        acts.forEach(function (w) {
          var a = el("button", "hs-menu-sm", esc(w));
          a.addEventListener("click", function () {
            if (n.onAction) n.onAction(n, w);
            else o.onAction && o.onAction(n, w);
            drop(t);
          });
          r.append(a);
        });
        b.append(r);
      }
      if (!n.firm)
        b.append(
          cross("dismiss " + n.title, function () {
            if (n.critical && n.onAction) n.onAction(n, "");
            t.all.forEach(function (x) {
              o.onDismiss && o.onDismiss(x);
            });
            drop(t);
          }),
        );
      clearTimeout(t.tm);
      if (!n.urgent && !n.critical) {
        var l = el("i", "hs-life");
        l.style.animationDuration = o.life + "ms";
        l.addEventListener("animationend", function (ev) {
          if (ev.animationName === "hs-drain") drop(t);
        });
        b.append(l);
        if (RM.matches)
          t.tm = setTimeout(function () {
            drop(t);
          }, o.life);
      }
    }
    return {
      push: push,
      clear: function () {
        queue = [];
        up.slice().forEach(function (t) {
          if (!t.n.critical) drop(t);
        });
      },
    };
  }

  /* ── color menu ── */
  var HARM = { free: null, triad: [0, 120, 240], opposite: [0, 180, 210], neighbours: [0, 35, 70] };
  function colorPanel(host, o) {
    o = o || {};
    var body = side(host, "right", "color menu", o, 83),
      key = "swirl",
      idx = 0,
      harm = "free",
      H = [],
      mine = false,
      SZ = 252,
      RR = 116;
    var tabs = plate("", el("div", "hs-tabs")),
      T = {};
    tabs.style.padding = "0 32px 0 8px";
    tabs.firstChild.style.padding = "8px 8px 8px 12px";
    [
      ["swirl", "swirl"],
      ["ink", "text"],
      ["accent", "accent"],
    ].forEach(function (t) {
      var b = el("button", "hs-menu-sm", t[1]);
      b.addEventListener("click", function () {
        key = t[0];
        idx = 0;
        pull();
      });
      T[t[0]] = b;
      tabs.firstChild.append(b);
    });
    var W = el("div", "hs-wheel"),
      cv = el("canvas"),
      cx = cv.getContext("2d"),
      hs = [0, 1, 2, 3].map(function () {
        return el("b");
      });
    W.append(cv);
    hs.forEach(function (h) {
      W.append(h);
    });
    W.tabIndex = 0;
    W.setAttribute("role", "slider");
    W.setAttribute("aria-label", "hue and strength");
    cv.width = cv.height = SZ * 2;
    cx.scale(2, 2);
    var inksRow = el("div", "hs-inks"),
      chips = [0, 1, 2, 3].map(function (i) {
        var b = el("button", "", String(i + 1));
        b.addEventListener("click", function () {
          idx = i;
          paint();
        });
        inksRow.append(b);
        return b;
      });
    var light = slider("lightness", {
      value: 0.5,
      steps: 100,
      onChange: function (v) {
        H[idx][2] = v;
        push();
      },
    });
    var hx = el("div", "hs-row hs-option", "<span>hex</span>"),
      hi = el("input", "hs-hex");
    hi.setAttribute("aria-label", "hex value");
    hi.spellcheck = false;
    hx.append(hi);
    hi.addEventListener("change", function () {
      var m = /^#?([0-9a-f]{6}|[0-9a-f]{3})$/i.exec(hi.value.trim());
      if (m) {
        H[idx] = hsl(m[1]);
        harm = "free";
        hr.set("free");
        push();
      } else paint();
    });
    var hr = choice("harmony", {
      options: Object.keys(HARM),
      onChange: function (v) {
        harm = v;
        if (HARM[v]) {
          idx = Math.min(idx, 2);
          link(0);
          push();
        } else paint();
      },
    });
    var note = el("div", "hs-small hs-2 hs-unit");
    note.style.cssText = "padding:6px 12px 4px;min-height:50px;text-wrap:pretty";
    var P = plate("hs-gap", W, inksRow, light, hx, hr, note),
      prog = el("button", "hs-row hs-option", '<span>other programs</span><span class="hs-val"></span>'),
      moves = choice("swirl moves", {
        options: Object.keys(MODES),
        onChange: function (v) {
          swirlMode(MODES[v]);
        },
      }),
      N = plate("hs-gap", nightRow(), moves, prog),
      take = el("button", "hs-menu-sm", "take the picture's"),
      foot = el("div"),
      rev = el("button", "hs-menu-sm", "revert to default"),
      back = el("button", "hs-menu-sm", "back");
    foot.style.cssText =
      "display:flex;flex-direction:column;align-items:flex-start;gap:8px;padding:18px 0 0 12px";
    rev.style.padding = back.style.padding = "4px 8px";
    foot.append(take, rev, back);
    take.style.padding = "4px 8px";
    take.hidden = true;
    rev.addEventListener("click", function () {
      theme.revert(key);
      harm = "free";
      hr.set("free");
      pull();
    });
    back.addEventListener("click", function () {
      o.onBack && o.onBack();
    });
    function link(k) {
      var f = HARM[harm];
      if (!f || key !== "swirl" || k > 2) return;
      var base = H[k][0] - f[k];
      [0, 1, 2].forEach(function (i) {
        H[i][0] = (((base + f[i]) % 360) + 360) % 360;
        if (H[i][1] < 0.2) H[i][1] = 0.8;
      });
    }
    function push() {
      mine = true;
      var c = H.map(function (h) {
        return fromHsl(h[0], h[1], h[2]);
      });
      theme.set(key, key === "swirl" ? c : c[0]);
      mine = false;
      paint();
    }
    function pull() {
      H = (key === "swirl" ? theme.get("swirl") : [theme.get(key)]).map(hsl);
      paint();
    }
    function at(i) {
      var a = (H[i][0] * Math.PI) / 180,
        r = clamp(H[i][1], 0, 1) * RR;
      return [SZ / 2 + Math.cos(a) * r, SZ / 2 + Math.sin(a) * r];
    }
    function paint() {
      Object.keys(T).forEach(function (k) {
        T[k].classList.toggle("hs-sel", k === key);
        T[k].setAttribute("aria-pressed", k === key);
      });
      var sw = key === "swirl";
      inksRow.hidden = hr.hidden = !sw;
      if (hr.hidden) hr.style.setProperty("display", "none", "important");
      else hr.style.removeProperty("display");
      cx.clearRect(0, 0, SZ, SZ);
      for (var y = 5; y < SZ; y += 9)
        for (var x = 5; x < SZ; x += 9) {
          var dx = x - SZ / 2 + 0.5,
            dy = y - SZ / 2 + 0.5,
            r = Math.hypot(dx, dy);
          if (r > RR + 6) continue;
          cx.fillStyle = fromHsl((Math.atan2(dy, dx) * 180) / Math.PI, Math.min(1, r / RR), 0.56);
          cx.beginPath();
          cx.arc(x + 0.5, y + 0.5, 3.6, 0, 7);
          cx.fill();
        }
      if (sw && HARM[harm]) {
        cx.strokeStyle = token("ink");
        cx.lineWidth = 2;
        cx.beginPath();
        [0, 1, 2].forEach(function (i) {
          var p = at(i);
          cx[i ? "lineTo" : "moveTo"](p[0], p[1]);
        });
        cx.closePath();
        cx.stroke();
      }
      hs.forEach(function (h, i) {
        h.hidden = !H[i];
        if (!H[i]) return;
        var p = at(i),
          c = fromHsl(H[i][0], H[i][1], H[i][2]);
        h.style.left = p[0] + "px";
        h.style.top = p[1] + "px";
        h.style.background = c;
        h.style.color = onColor(c);
        h.textContent = sw ? i + 1 : "";
        h.className = i === idx ? "on" : "";
      });
      chips.forEach(function (b, i) {
        if (!H[i]) return;
        var c = fromHsl(H[i][0], H[i][1], H[i][2]);
        b.style.background = c;
        b.style.color = onColor(c);
        b.setAttribute("aria-pressed", i === idx);
        b.setAttribute("aria-label", "swirl ink " + (i + 1) + ", " + c);
      });
      var c = fromHsl(H[idx][0], H[idx][1], H[idx][2]),
        pl = token("plate");
      light.set(H[idx][2], true);
      if (document.activeElement !== hi) hi.value = c;
      W.setAttribute("aria-valuetext", c);
      W.setAttribute("aria-valuenow", Math.round(H[idx][0]));
      if (sw)
        note.textContent =
          idx === 1
            ? "also colors your messages and the count."
            : idx === 2
              ? "also colors captions, urgent and heavy."
              : idx === 0
                ? "covers the most."
                : "covers the least.";
      else {
        var used = token(key).toUpperCase(),
          k = contrast(used, pl).toFixed(1);
        note.textContent =
          "reads at " +
          k +
          ":1 on the sheet." +
          (theme.custom(key) && used !== c ? " as text it shows as " + used + ", so it stays readable." : "");
      }
      rev.style.opacity = theme.custom(key) ? 1 : 0.45;
      rev.setAttribute("aria-disabled", !theme.custom(key));
    }
    function grab(e, pick) {
      var r = W.getBoundingClientRect(),
        k = r.width / SZ,
        x = (e.clientX - r.left) / k - SZ / 2,
        y = (e.clientY - r.top) / k - SZ / 2;
      if (pick && key === "swirl") {
        var b = 1e9;
        H.forEach(function (h, i) {
          var p = at(i),
            d = Math.hypot(p[0] - SZ / 2 - x, p[1] - SZ / 2 - y);
          if (d < b) {
            b = d;
            if (d < 26) idx = i;
          }
        });
        if (b < 26) return paint();
      }
      H[idx][0] = ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
      H[idx][1] = clamp(Math.hypot(x, y) / RR, 0, 1);
      if (key === "ink" && !theme.custom("ink")) H[0][2] = theme.mode === "night" ? 0.85 : 0.2;
      link(idx);
      push();
    }
    W.addEventListener("pointerdown", function (e) {
      W.setPointerCapture(e.pointerId);
      grab(e, true);
    });
    W.addEventListener("pointermove", function (e) {
      if (e.buttons) grab(e);
    });
    W.addEventListener("keydown", function (e) {
      var k = { ArrowLeft: [-4, 0], ArrowRight: [4, 0], ArrowUp: [0, 0.04], ArrowDown: [0, -0.04] }[e.key];
      if (!k) return;
      e.preventDefault();
      H[idx][0] = (H[idx][0] + k[0] + 360) % 360;
      H[idx][1] = clamp(H[idx][1] + k[1], 0, 1);
      link(idx);
      push();
    });
    theme.on(function () {
      if (!mine) pull();
    });
    pull();
    var end = el("div");
    end.style.cssText =
      "flex:1;min-height:0;display:flex;align-items:flex-end;padding:0 0 2px 12px;overflow:hidden";
    var spot = el("div");
    end.append(spot);
    fixture(host, spot, mark("brain", 92));
    plates(body, [tabs, P, N, foot, end]);
    var subs = subMenus(host);
    modeSubs.push(function (m) {
      moves.set(
        Object.keys(MODES).filter(function (k) {
          return MODES[k] === m;
        })[0],
      );
    });
    function who() {
      var n = ["gtk", "qt", "kitty", "vscode"].filter(function (k) {
        return APPS2[k];
      }).length;
      prog.lastChild.innerHTML = (n === 4 ? "all 4" : n ? n + " of 4" : "none") + icon("next");
    }
    who();
    prog.addEventListener("click", function () {
      subs.open("programs", function (b) {
        programs(b, who);
      });
    });
    take.addEventListener("click", function () {
      var i = o.picture();
      theme.set("swirl", i.swirl);
      theme.set("accent", i.accent);
      pull();
    });
    return {
      pick: function (k) {
        key = k;
        idx = 0;
        pull();
      },
      back: function () {
        return subs.close();
      },
      ready: function () {
        take.hidden = !(o.picture && o.picture());
      },
    };
  }

  /* ── ask menu ── */
  function askPanel(host, o) {
    o = o || {};
    var V = o.vitals || demoVitals(),
      notes =
        o.notes ||
        function () {
          return NOTES;
        },
      body = side(host, "left", "ask menu", o, 12),
      subs,
      model = o.model || "claude sonnet 5.6",
      on = {},
      chats = CHATS.map(function (c) {
        return Object.assign({}, c);
      }),
      cur = null,
      busy = 0,
      up,
      eff = "medium",
      drop,
      last = "",
      always = {};
    TOOLS.forEach(function (t) {
      on[t[0]] = !!t[2];
    });
    var top = el("div", "hs-ask-top"),
      bc = el("button", "hs-menu-sm", "chats"),
      ttl = el("span", "hs-small hs-2"),
      bn = el("button", "hs-menu-sm", "new"),
      cap = el("div"),
      Q = el("div", "hs-plate hs-plate--r"),
      T = el("div", "hs-thread"),
      F = el("form", "hs-plate hs-plate--r hs-ask-f"),
      I = el("input", "hs-in"),
      S = el("button", "hs-menu-sm", "send"),
      low = el("div", "hs-ask-low"),
      bm = el("button", "hs-cellbtn"),
      bt = el("button", "hs-cellbtn");
    top.append(bc, ttl, bn);
    cap.style.cssText = "padding:14px 0 8px 32px;flex:none";
    cap.append(el("span", "hs-caption", "pick a question"));
    T.setAttribute("aria-live", "polite");
    S.type = "submit";
    I.placeholder = "ask anything";
    I.setAttribute("aria-label", "ask anything");
    S.hidden = true;
    I.addEventListener("input", function () {
      S.hidden = !busy && !I.value.trim();
    });
    var row = el("div", "hs-field");
    row.append(I, S);
    low.append(bm, bt);
    F.append(row, low);
    var A = {
      "why is the fan loud?": function () {
        return {
          use: [["tool", "read the sensors", "cpu, gpu, fans"]],
          text:
            "the cpu is at **" +
            pct(V.cpu) +
            "** and " +
            Math.round(V.ct) +
            " °C, so the fan is " +
            (V.ct > 70 ? "right to be loud." : "about to calm down by itself.") +
            "\n\n| part | load | heat |\n|---|---|---|\n| cpu | " +
            pct(V.cpu) +
            " | " +
            Math.round(V.ct) +
            " °C |\n| gpu | " +
            pct(V.gpu) +
            " | " +
            Math.round(V.gt) +
            " °C |\n\nmost of it is `" +
            V.top +
            "` with " +
            V.topPct +
            "%. close a few tabs first.",
        };
      },
      "summarise my notifications": function () {
        var n = notes();
        return {
          use: [["bell", "read the notifications", n.length + " waiting"]],
          text: n.length
            ? "## one needs you\n- **" +
              n
                .concat()
                .sort(function (a, b) {
                  return (b.urgent || 0) - (a.urgent || 0);
                })
                .slice(0, 4)
                .map(function (x) {
                  return x.app + "**: " + x.title;
                })
                .join("\n- **")
            : "nothing is waiting.",
        };
      },
      "how do i float a window?": function () {
        return {
          text: "one line in `~/.config/hypr/keys.conf`:\n```bash\n# super and v float the window\nbind = SUPER, V, togglefloating\n```\n1. add the line\n2. save the file, hyprland reads it at once\n\n> a floating window keeps its size when you put it back.",
        };
      },
      "clean the package cache": function () {
        return {
          use: [["folder", "looked at /var/cache/pacman", "214 packages, 9.6 GB"]],
          ask: "paccache -rk1",
          text: "done. one version of each package stays, in case an update goes wrong.\n- freed **7.9 GB**\n- kept 71 packages",
        };
      },
    };
    var ghost = el("div");
    ghost.style.cssText = "margin:auto";
    T.append(ghost);
    var ant = fixture(host, ghost, mark("antenna", 104));
    function label() {
      bm.innerHTML =
        "<span>" + esc(model) + "</span>" + (/^claude/.test(model) ? "<i>" + eff + "</i>" : "") + icon("up");
      var n = TOOLS.filter(function (t) {
        return on[t[0]];
      }).length;
      bt.innerHTML =
        icon("tool") + "<span>" + (n ? n + (n > 1 ? " tools" : " tool") : "no tools") + "</span>";
      bm.setAttribute("aria-label", "model: " + model);
      ttl.textContent = cur ? cur.t : "";
    }
    function clean() {
      cap.hidden = Q.hidden = !!last;
    }
    function down() {
      T.scrollTop = T.scrollHeight;
    }
    /* what it did, one line each. Press one to see what came back */
    function step(use) {
      var d = el("div", "hs-did"),
        b = el(
          "button",
          "",
          icon(use[0]) + "<span>" + esc(use[1]) + "</span><i>" + esc(use[2] || "") + "</i>",
        );
      d.append(b);
      T.append(d);
      return d;
    }
    /* it asks before it runs anything. The command is there in full */
    function permit(cmd, yes) {
      var p = el("div", "hs-permit"),
        b = el("div", "hs-toast-a"),
        w = el("div", "hs-code", "<pre>" + lights(cmd) + "</pre>");
      p.append(el("span", "hs-caption", "wants to run"), w);
      [
        ["run", 1],
        ["always", 2],
        ["no", 0],
      ].forEach(function (x) {
        var q = el("button", "hs-menu-sm", x[0]);
        q.addEventListener("click", function () {
          b.remove();
          p.firstChild.remove();
          if (x[1] === 2) always[cmd.split(" ")[0]] = 1;
          p.replaceWith(
            step(["keys", x[1] ? "ran " + cmd.split(" ")[0] : "did not run", x[1] ? "0.8 s" : "you said no"]),
          );
          yes(!!x[1]);
        });
        b.append(q);
      });
      p.append(b);
      T.append(p);
      down();
    }
    function finish(a, q, text) {
      busy = 0;
      I.placeholder = "ask anything";
      S.textContent = "send";
      S.hidden = !I.value.trim();
      markdown(a, text, {
        onRun: function (c) {
          permit(c, function (ok) {
            if (ok) down();
          });
        },
      });
      var r = el("div", "hs-ask-act"),
        c = el("button", "hs-menu-xs", "copy"),
        g = el("button", "hs-menu-xs", "again");
      c.addEventListener("click", function () {
        copyText(text);
        c.textContent = "copied";
        setTimeout(function () {
          c.textContent = "copy";
        }, 1200);
      });
      g.addEventListener("click", function () {
        r.remove();
        a.remove();
        answer(q);
      });
      [].forEach.call(T.querySelectorAll(".hs-ask-act"), function (x) {
        x.remove();
      });
      r.append(c, g);
      T.append(r);
      down();
    }
    function write(q, text) {
      var a = el("div", "hs-it"),
        w = text.split(/(?<=\s)/),
        n = 0,
        my = busy;
      T.append(a);
      if (RM.matches || o.instant) return finish(a, q, text);
      (function go() {
        if (busy !== my) return;
        n += 3;
        if (n >= w.length) return finish(a, q, text);
        markdown(a, w.slice(0, n).join(""));
        down();
        setTimeout(go, 34);
      })();
      S._stop = function () {
        finish(a, q, w.slice(0, n).join(""));
      };
    }
    function answer(q) {
      var my = (busy = Date.now() + Math.random()),
        R2 = (
          A[q] ||
          function () {
            return {
              text:
                "this preview only answers the questions above. in the shell, this goes to `" + model + "`.",
            };
          }
        )(),
        wait = el("div", "hs-quiet", "loading");
      T.append(wait);
      down();
      S.hidden = false;
      S.textContent = "stop";
      I.placeholder = "";
      S._stop = function () {
        busy = 0;
        I.placeholder = "ask anything";
        wait.remove();
        S.textContent = "send";
        S.hidden = !I.value.trim();
      };
      setTimeout(
        function () {
          if (busy !== my) return;
          wait.remove();
          (R2.use || []).forEach(step);
          if (R2.ask && !always[R2.ask.split(" ")[0]])
            return permit(R2.ask, function (ok) {
              if (ok) write(q, R2.text);
              else
                finish(
                  T.appendChild(el("div", "hs-it")),
                  q,
                  "then nothing changes. the cache keeps growing, so it is worth a look in a month.",
                );
            });
          if (R2.ask) step(["keys", "ran " + R2.ask.split(" ")[0], "0.8 s"]);
          write(q, R2.text);
        },
        o.instant ? 0 : 700,
      );
    }
    function say(q) {
      q = q.trim();
      if (!q || busy) return;
      if (ant) {
        var gone = ant;
        ant = null;
        unmosh(gone, function () {
          gone.remove();
        });
        setTimeout(function () {
          gone.remove();
        }, 900);
        ghost.remove();
      }
      if (!last) {
        cur = { t: q.replace(/\?$/, ""), w: "today", h: "now" };
        chats.unshift(cur);
      }
      last = q;
      clean();
      label();
      var y = el("div", "hs-you");
      y.textContent = q;
      T.append(y);
      answer(q);
    }
    function fresh() {
      busy = 0;
      last = "";
      cur = null;
      T.innerHTML = "";
      I.placeholder = "ask anything";
      S.textContent = "send";
      S.hidden = !I.value.trim();
      T.append(ghost);
      if (!ant) {
        ant = fixture(host, ghost, mark("antenna", 104));
        mosh(ant, 0);
      }
      clean();
      label();
      I.focus({ preventScroll: true });
    }
    Object.keys(A).forEach(function (q) {
      var b = el("button", "hs-row hs-option");
      b.style.setProperty("grid-template-columns", "1fr", "important");
      b.textContent = q;
      b.addEventListener("click", function () {
        say(q);
      });
      Q.append(b);
    });
    function openChats() {
      subs.open("chats", function (b) {
        var f = el("input", "hs-in"),
          w = el("div", "hs-chats");
        f.placeholder = "find a chat";
        f.setAttribute("aria-label", "find a chat");
        f.style.padding = "0 12px";
        b.append(f, w);
        function draw() {
          var q = f.value.trim().toLowerCase(),
            g = "";
          w.innerHTML = "";
          chats
            .filter(function (c) {
              return c.t.toLowerCase().indexOf(q) >= 0;
            })
            .forEach(function (c) {
              if (c.w !== g) {
                g = c.w;
                w.append(el("div", "hs-head hs-lab", g));
              }
              var r = el("div", "hs-task hs-chat"),
                x = el("button", "", "<span></span><i>" + esc(c.h) + "</i>");
              x.firstChild.textContent = c.t;
              if (c === cur) r.setAttribute("data-on", "");
              x.addEventListener("click", function () {
                subs.close();
                if (c === cur) return;
                fresh();
                var k = Object.keys(A)[chats.indexOf(c) % 3];
                chats.splice(chats.indexOf(c), 1);
                last = "x";
                say(k);
                chats.shift();
                chats.unshift(c);
                cur = c;
                label();
              });
              r.append(
                x,
                cross("throw away " + c.t, function () {
                  chats.splice(chats.indexOf(c), 1);
                  if (c === cur) fresh();
                  draw();
                }),
              );
              w.append(r);
            });
          if (!w.children.length) w.append(el("div", "hs-quiet hs-unit hs-lab", "no such chat"));
        }
        f.addEventListener("input", draw);
        draw();
      });
    }
    /* models and tools open right over their button, and the list is under the pointer that opened it */
    drop = el("div", "hs-up");
    drop.hidden = true;
    F.append(drop);
    function shutUp() {
      if (!up) return false;
      up.setAttribute("aria-expanded", "false");
      up = null;
      show(drop, false);
      return true;
    }
    function lift(b, fill) {
      if (up === b) return shutUp();
      if (up) up.setAttribute("aria-expanded", "false");
      up = b;
      b.setAttribute("aria-expanded", "true");
      fill();
      drop.classList.remove("hs-open");
      drop.hidden = true;
      show(drop, true);
      var f = drop.querySelector('[aria-checked="true"]') || drop.querySelector("button");
      f && f.focus({ preventScroll: true });
    }
    function pickRow(n, sub, on, key, f) {
      var r = el(
        "button",
        "hs-up-r",
        "<span>" +
          esc(n) +
          (sub ? "<i>" + esc(sub) + "</i>" : "") +
          "</span><b>" +
          (on ? icon("check") : key || "") +
          "</b>",
      );
      r.type = "button";
      r.setAttribute("role", "menuitemradio");
      r.setAttribute("aria-checked", !!on);
      r.addEventListener("click", f);
      drop.append(r);
      return r;
    }
    function goRow(n, val, f) {
      var r = el("button", "hs-up-r", "<span>" + n + "</span><em>" + val + "</em>" + icon("next"));
      r.type = "button";
      r.addEventListener("click", function () {
        f();
        drop.querySelector("button").focus({ preventScroll: true });
      });
      drop.append(r);
    }
    function rule() {
      drop.append(el("hr"));
    }
    function head(t) {
      var r = el("button", "hs-up-r hs-up-h", icon("prev") + "<span>" + t + "</span>");
      r.type = "button";
      r.addEventListener("click", models);
      drop.append(r);
    }
    function take(n) {
      return function () {
        model = n;
        label();
        shutUp();
        I.focus({ preventScroll: true });
      };
    }
    function models() {
      drop.innerHTML = "";
      var L = MODELS[0].concat();
      if (
        !L.some(function (m) {
          return m[0] === model;
        })
      )
        L.unshift(
          MODELS[1].filter(function (m) {
            return m[0] === model;
          })[0],
        );
      L.forEach(function (m, i) {
        pickRow(m[0], m[1], m[0] === model, i + 1, take(m[0]));
      });
      rule();
      if (/^claude/.test(model)) goRow("effort", eff, efforts);
      goRow("more models", "", rest);
    }
    function efforts() {
      drop.innerHTML = "";
      head("effort");
      [
        ["low", "quick answers"],
        ["medium", ""],
        ["high", "thinks longer"],
      ].forEach(function (e, i) {
        pickRow(e[0], e[1], e[0] === eff, i + 1, function () {
          eff = e[0];
          label();
          shutUp();
          I.focus({ preventScroll: true });
        });
      });
    }
    function rest() {
      drop.innerHTML = "";
      head("more models");
      MODELS[1].forEach(function (m, i) {
        pickRow(m[0], m[1], m[0] === model, i + 1, take(m[0]));
      });
    }
    function tools() {
      drop.innerHTML = "";
      TOOLS.forEach(function (t) {
        drop.append(
          toggle(t[1], {
            on: on[t[0]],
            state: t[0] === "run" ? "asks first" : "on",
            onChange: function (v) {
              on[t[0]] = v;
              label();
            },
          }),
        );
      });
    }
    function openModels() {
      lift(bm, models);
    }
    function openTools() {
      lift(bt, tools);
    }
    drop.addEventListener("keydown", function (e) {
      var L = [].slice.call(drop.querySelectorAll("button")),
        i = L.indexOf(document.activeElement),
        d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
      if (d) L[(i + d + L.length) % L.length].focus();
      else if (/^[1-9]$/.test(e.key) && up === bm) {
        var r = drop.querySelectorAll("[aria-checked]")[e.key - 1];
        r && r.click();
      } else if (e.key === "Escape") {
        shutUp();
        I.focus({ preventScroll: true });
      } else return;
      e.preventDefault();
      e.stopPropagation();
    });
    host.addEventListener("pointerdown", function (e) {
      if (up && !drop.contains(e.target) && !up.contains(e.target)) shutUp();
    });
    bc.addEventListener("click", openChats);
    bn.addEventListener("click", fresh);
    bm.addEventListener("click", openModels);
    bt.addEventListener("click", openTools);
    bm.type = bt.type = "button";
    F.addEventListener("submit", function (e) {
      e.preventDefault();
      if (busy) return S._stop && S._stop();
      say(I.value);
      I.value = "";
      S.hidden = !busy;
    });
    label();
    plates(body, [top, cap, Q, T, F]);
    subs = subMenus(host);
    return {
      say: say,
      focus: function () {
        I.focus({ preventScroll: true });
      },
      back: function () {
        return shutUp() || subs.close();
      },
      fresh: fresh,
      open: function (n) {
        ({ chats: openChats, model: openModels, tools: openTools })[n]();
      },
    };
  }

  /* ── run ── */
  var APPS = [
    ["kitty", "terminal"],
    ["zen browser", "web"],
    ["yazi file manager", "files"],
    ["code", "editor"],
    ["steam", "games"],
    ["stellarium", "sky map"],
    ["mpv", "media"],
    ["obsidian", "notes"],
    ["gimp", "images"],
    ["calendar", "agenda"],
    ["system monitor", "btop"],
    ["blender", "3d"],
  ].map(function (a) {
    return { name: a[0], sub: a[1] };
  });
  function fuzzy(q, t) {
    var i = 0,
      hits = [],
      score = 0,
      s = t.toLowerCase(),
      at = s.indexOf(q);
    if (at >= 0) {
      for (var k = 0; k < q.length; k++) hits.push(at + k);
      return { hits: hits, score: 100 - at - (at && s[at - 1] !== " " ? 20 : 0) };
    }
    for (var j = 0; j < s.length && i < q.length; j++)
      if (s[j] === q[i]) {
        score += hits[hits.length - 1] === j - 1 ? 3 : !j || s[j - 1] === " " ? 2 : 0;
        hits.push(j);
        i++;
      }
    return i === q.length ? { hits: hits, score: score } : null;
  }
  /* + - * / ^ % and brackets */
  function calc(s) {
    if (!/^[\d\s.+\-*\/()^%]+$/.test(s) || !/\d\s*[+\-*\/^%]\s*[\d(.\-]/.test(s)) return null;
    var t = s.match(/\d*\.?\d+|[+\-*\/()^%]/g),
      p = 0;
    function atom() {
      var x = t[p++];
      if (x === "-") return -atom();
      if (x === "(") {
        var v = sum();
        p++;
        return v;
      }
      return parseFloat(x);
    }
    function pow() {
      var a = atom();
      return t[p] === "^" ? (p++, Math.pow(a, pow())) : a;
    }
    function mul() {
      var a = pow();
      while (/^[*\/%]$/.test(t[p])) {
        var o = t[p++],
          b = pow();
        a = o === "*" ? a * b : o === "/" ? a / b : a % b;
      }
      return a;
    }
    function sum() {
      var a = mul();
      while (/^[+-]$/.test(t[p])) a = t[p++] === "+" ? a + mul() : a - mul();
      return a;
    }
    var r = sum();
    return isFinite(r) ? +r.toPrecision(12) : null;
  }
  function run(host, o) {
    o = Object.assign({ windows: {}, active: 1, count: 8 }, o);
    host.classList.add("hs-run");
    var top = el("div", "hs-run-top"),
      a = el("canvas"),
      b = el("canvas"),
      I = el("input", "hs-in"),
      ws = el("div", "hs-run-ws"),
      L = el("div", "hs-run-list"),
      first = 1,
      sel = 0,
      wsel = 0,
      ring = el("i", "hs-run-ring"),
      items = [],
      active = o.active,
      last = "";
    L.hidden = true;
    L.setAttribute("role", "listbox");
    I.placeholder = "run anything";
    I.setAttribute("aria-label", "run: app, command, sum or search");
    I.spellcheck = false;
    top.append(a, I, b);
    host.append(top, ws, L);
    cut(a, "slash");
    cut(b, "slash", "left");
    var s = { screen: o.root, panel: top, eye: [0.06, 0.2], seed: 64 };
    swirl(a, s);
    swirl(b, Object.assign({}, s, { eye: [0.94, 0.8], seed: 71 }));
    function drawWs() {
      first = active <= 5 ? 1 : Math.min(active - 2, o.count - 4);
      ws.innerHTML = "";
      for (var i = 0; i < 5; i++)
        (function (n, i) {
          var c = el("button"),
            w = o.windows[n] || [];
          c.style.setProperty("--i", i);
          c.setAttribute(
            "aria-label",
            "workspace " +
              n +
              (w.length
                ? ": " +
                  w
                    .map(function (x) {
                      return x.app;
                    })
                    .join(", ")
                : ", empty"),
          );
          if (n === active) c.setAttribute("aria-current", "true");
          if (!w.length) digits(c, String(n), { pitch: 7 });
          w.forEach(function (x, j) {
            var kind = /kitty|btop/.test(x.app)
                ? "term"
                : /mpv/.test(x.app)
                  ? "media"
                  : /code/.test(x.app)
                    ? "code"
                    : "web",
              m = el(
                "span",
                "hs-mini hs-mini--" + kind,
                '<i></i><span class="hs-tile">' + esc(x.app[0]) + "</span>",
              ),
              full = x.w > 0.9 && x.h > 0.9;
            m.style.setProperty("--mx", full ? 0 : x.w > 0.9 ? 0 : x.x + x.w / 2 < 0.5 ? "-115%" : "115%");
            m.style.setProperty(
              "--my",
              full ? "115%" : x.w > 0.9 ? (x.y + x.h / 2 < 0.5 ? "-115%" : "115%") : 0,
            );
            m.style.setProperty("--j", j);
            m.style.cssText +=
              ";left:" +
              (2 + x.x * 96) +
              "%;top:" +
              (3 + x.y * 94) +
              "%;width:" +
              (x.w * 96 - 1) +
              "%;height:" +
              (x.h * 94 - 1) +
              "%";
            c.append(m);
          });
          c.addEventListener("click", function () {
            o.onWorkspace && o.onWorkspace(n);
          });
          c.addEventListener("pointerenter", function () {
            wsel = i;
            markWs();
          });
          ws.append(c);
        })(first + i, i);
      ws.append(ring);
      wsel = active - first;
      markWs();
    }
    function play() {
      clearTimeout(ws._t);
      var T = carry(
        ws,
        function () {
          ws.classList.remove("hs-wsin", "hs-wsout");
          ws.classList.add("hs-wsin");
        },
        true,
      );
      ws._t = setTimeout(function () {
        ws.classList.remove("hs-wsin");
        free(ws);
      }, T + 16);
    }
    function fold(away) {
      if (away === (ws.hidden || ws.classList.contains("hs-wsout"))) return;
      clearTimeout(ws._t);
      if (!away) {
        ws.hidden = false;
        return play();
      }
      var T = carry(
        ws,
        function () {
          ws.classList.remove("hs-wsin");
          ws.classList.add("hs-wsout");
        },
        false,
      );
      ws._t = setTimeout(
        function () {
          ws.hidden = true;
          ws.classList.remove("hs-wsout");
          free(ws);
        },
        RM.matches ? 0 : T + 16,
      );
    }
    function hit(name, h) {
      return name
        .split("")
        .map(function (c, i) {
          return h.indexOf(i) >= 0 ? "<u>" + esc(c) + "</u>" : esc(c);
        })
        .join("");
    }
    function search() {
      var raw = I.value.trim(),
        q = raw.toLowerCase();
      var fresh = L.hidden;
      L.hidden = !q;
      fold(!!q);
      L.classList.remove("hs-open");
      if (!q) return;
      last = raw;
      var r = calc(raw);
      var apps = APPS.map(function (x) {
        var f = fuzzy(q, x.name);
        return f && { app: x, f: f };
      })
        .filter(Boolean)
        .sort(function (x, y) {
          return y.f.score - x.f.score;
        })
        .slice(0, 5);
      items = apps.map(function (x) {
        return {
          html:
            '<span class="hs-tile">' +
            esc(x.app.name[0]) +
            '</span><span class="hs-menu-sm">' +
            hit(x.app.name, x.f.hits) +
            '</span><span class="hs-small hs-2">' +
            x.app.sub +
            "</span>",
          act: "open",
          go: function () {
            o.onRun && o.onRun(x.app);
          },
        };
      });
      if (r !== null)
        items.unshift({
          html:
            '<span class="hs-tile">=</span><span class="hs-option" style="font-weight:600">' + r + "</span>",
          act: "copy",
        });
      var n = items.length;
      items.push(
        {
          html:
            '<span class="hs-small hs-2" style="width:76px">command</span><span class="hs-option">' +
            esc(raw) +
            "</span>",
          act: "run",
        },
        {
          html:
            '<span class="hs-small hs-2" style="width:76px">web</span><span class="hs-option">' +
            esc(raw) +
            "</span>",
          act: "search",
        },
      );
      L.innerHTML = '<div class="rule"></div>';
      items.forEach(function (it, i) {
        if (i === n && n) L.append(el("div", "rule"));
        var c = el("button", "", it.html + '<span class="do hs-small">' + it.act + "</span>");
        c.setAttribute("role", "option");
        c.tabIndex = -1;
        c.addEventListener("pointermove", function () {
          if (sel !== i) pick(i);
        });
        c.addEventListener("click", function () {
          go(i);
        });
        it.el = c;
        L.append(c);
      });
      pick(0);
      if (fresh) {
        cascade(L);
        L.classList.add("hs-open");
      }
    }
    function pick(i) {
      sel = i;
      items.forEach(function (it, k) {
        it.el.setAttribute("aria-selected", k === i);
        var n = it.el.querySelector(".hs-menu-sm");
        n && n.classList.toggle("hs-sel", k === i);
      });
    }
    function go(i) {
      var it = items[i];
      it && it.go && it.go();
      o.onClose && o.onClose();
    }
    function markWs() {
      [].forEach.call(ws.querySelectorAll("button"), function (c, i) {
        c.setAttribute("aria-selected", i === wsel);
      });
      ring.style.setProperty("--at", wsel);
    }
    I.addEventListener("input", search);
    I.addEventListener("keydown", function (e) {
      var k = e.key,
        down = k === "ArrowDown" || (e.ctrlKey && k === "j"),
        up = k === "ArrowUp" || (e.ctrlKey && k === "k"),
        n = items.length;
      if (!L.hidden) {
        if (down) pick((sel + 1) % n);
        else if (up) pick((sel + n - 1) % n);
        else if (k === "Enter") go(sel);
        else return;
      } else if (
        k === "Tab" ||
        ((k === "ArrowLeft" || k === "ArrowRight") &&
          (!I.value || I.selectionEnd - I.selectionStart === I.value.length))
      ) {
        wsel = (wsel + (k === "ArrowLeft" || e.shiftKey ? 4 : 1)) % 5;
        markWs();
      } else if (k === "Enter") {
        if (wsel + first !== active) o.onWorkspace && o.onWorkspace(wsel + first);
        else if (I.value) {
          search();
          go(0);
        }
      } else if (down && I.value) search();
      else return;
      e.preventDefault();
    });
    drawWs();
    return {
      setActive: function (n) {
        active = n;
        drawWs();
      },
      type: function (t) {
        I.value = t;
        search();
      },
      ready: function () {
        L.hidden = true;
        clearTimeout(ws._t);
        ws.hidden = false;
        drawWs();
        play();
        I.value = last;
        I.focus({ preventScroll: true });
        I.select();
      },
    };
  }
  var QUIT = [
    ["lock", "everything keeps running", "lock"],
    ["sleep", "windows stay where they are", "sleep"],
    ["hibernate", "off, windows come back", "hibernate"],
    ["log out", "every window closes", "exit", 1],
    ["restart", "every window closes", "restart", 1],
    ["firmware", "restarts into the bios setup", "chip", 1],
    ["shut down", "unsaved work is lost", "power", 1],
  ].map(function (a) {
    return { name: a[0], sub: a[1], icon: a[2], ends: a[3] };
  });
  function quitMenu(host, o) {
    o = o || {};
    host.classList.add("hs-card");
    var A = el("div", "hs-card-col"),
      c = el("canvas"),
      B = el("div", "hs-card-main", '<span class="hs-title">quit menu</span>'),
      l = el("div"),
      w = el("span", "hs-caption"),
      busy = o.busy || "",
      can =
        o.can ||
        QUIT.map(function (q) {
          return q.name;
        }),
      sure = null;
    w.hidden = true;
    w.classList.add("hs-card-cap");
    A.append(c);
    B.append(w, l);
    host.append(A, B);
    swirl(c, { screen: o.root, panel: A, eye: [0.6, 0.45], seed: 5 });
    cut(c, "slash", "down");
    /* something is still working: the caption says what, and leaving asks once more */
    var m = menu(
      l,
      QUIT.filter(function (q) {
        return can.indexOf(q.name) >= 0;
      }),
      {
        onPick: function (it) {
          if (busy && it.ends && sure !== it) {
            calm();
            sure = it;
            var b = [].filter.call(l.children, function (x) {
              return x.getAttribute("aria-selected") === "true";
            })[0];
            b.firstChild.textContent = "sure?";
            b.lastChild.textContent = busy + " stops halfway";
            sure.b = b;
            return;
          }
          calm();
          o.onClose && o.onClose();
          o.onPick && o.onPick(it.name);
        },
      },
    );
    /* the icon comes after the word in the tree and before it on screen, so that the word stays the first child */
    l.classList.add("hs-list--i");
    QUIT.filter(function (q) {
      return can.indexOf(q.name) >= 0;
    }).forEach(function (q, i) {
      var x = el("i", "", icon(q.icon));
      l.children[i].insertBefore(x, l.children[i].lastChild);
    });
    function calm() {
      if (sure) {
        sure.b.firstChild.textContent = sure.name;
        sure.b.lastChild.textContent = sure.sub;
        sure = null;
      }
    }
    l.addEventListener("pointerover", function (e) {
      var b = e.target.closest("button");
      if (sure && b !== sure.b) calm();
    });
    l.addEventListener(
      "keydown",
      function (e) {
        if (/Arrow|^[jk]$/.test(e.key)) calm();
      },
      true,
    );
    function set(b) {
      busy = b || "";
      calm();
      w.hidden = !busy;
      w.textContent = busy + " is running";
    }
    set(busy);
    return {
      focus: function () {
        calm();
        l.focus({ preventScroll: true });
      },
      busy: set,
    };
  }

  /* ── bar: cells stand still. The sheet and the swirl behind them do the moving. ── */
  function bar(host, o) {
    o = Object.assign({ weather: null, pacman: 12, aur: 3, layouts: ["ch fr", "us"], tray: TRAY }, o);
    if (typeof o.weather === "string")
      o.weather = Object.assign(demoWeather(), { now: parseInt(o.weather, 10) });
    var V = o.vitals || demoVitals(),
      W = o.weather || demoWeather(),
      P = o.player || demoPlayer(o.media ? [{ title: o.media, by: "", length: 228, seed: 77 }] : null),
      g = function () {
        return el("div", "hs-g");
      },
      l = g(),
      m = g(),
      r = g(),
      ttl = el("span", "hs-ttl"),
      med = el("button", "hs-cell hs-media", "<span></span><span></span>"),
      vit = el("div"),
      ws = el("nav"),
      tm = el(
        "span",
        "hs-cell",
        '<span class="hs-menu-xs" style="color:var(--ink);transform:translateY(1px)"></span><span class="hs-2"></span>',
      ),
      wx = el("button", "hs-cell", icon(W.icon) + esc(W.now + " °C")),
      up = el(
        "span",
        "hs-cell",
        '<span aria-label="pacman">' +
          solid("pacman") +
          "<b>" +
          o.pacman +
          '</b></span><hr><span aria-label="aur">' +
          solid("arch") +
          "<b>" +
          o.aur +
          "</b></span>",
      ),
      tr = el("div"),
      st = el(
        "button",
        "hs-cell",
        "<span></span>" + '<span class="hs-count"></span>' + icon("wired") + icon("bluetooth"),
      ),
      rc = el("button", "hs-cell hs-rec", icon("camera") + "<b></b>"),
      foc = el("button", "hs-cell hs-foc", icon("hour") + "<b></b>"),
      c1 = el("canvas", "hs-bar-sw"),
      c2 = el("canvas", "hs-bar-sw"),
      bg = el("div", "hs-bar-bg"),
      cnt = st.querySelector(".hs-count");
    host.classList.add("hs-bar");
    st.setAttribute("aria-label", "control menu");
    st.addEventListener("click", function () {
      o.onStatus && o.onStatus();
    });
    clock(tm.firstChild);
    clock(tm.lastChild, "short");
    ws.setAttribute("aria-label", "workspaces");
    l.append(ttl, c1, med, vit);
    m.append(ws);
    rc.hidden = true;
    rc.setAttribute("aria-label", "stop recording");
    rc.addEventListener("click", function () {
      o.onStop && o.onStop();
    });
    r.append(rc, foc, tm, wx, c2, up);
    if (o.tray) r.append(tr);
    r.append(st);
    host.append(bg, l, m, r);
    var so = { screen: o.root, panel: host, scale: 74 },
      s1 = swirl(c1, Object.assign({ eye: [0.2, 0.4], seed: 18 }, so)),
      s2 = swirl(c2, Object.assign({ eye: [0.72, 0.6], seed: 39 }, so));
    cut(c1, "rake");
    cut(c2, "slash", "left");
    vitals(vit, V, { pops: host, bar: host, show: o.show, plain: ["bat"] });
    function setTitle(app, path) {
      ttl.innerHTML = app
        ? '<span class="hs-head">' +
          esc(app) +
          '</span>&nbsp; <span class="hs-2">' +
          esc(path || "") +
          "</span>"
        : '<span class="hs-head">desktop</span>';
    }
    setTitle(o.title || null, o.path);
    /* playing: left opens the readout, middle pauses, right is next */
    var mp = mediaReadout(P, o.root),
      wp = weatherReadout(W);
    host.append(mp, wp);
    var mr = readout(med, mp, host, { w: 372, hold: 1 }),
      wr = readout(wx, wp, host, { w: 372, hold: 1, mid: 1 });
    wx.setAttribute("aria-label", "weather, " + W.now + " degrees, " + W.sky);
    P.on(function () {
      med.firstChild.innerHTML = icon(P.playing ? "note" : "pause");
      med.lastChild.textContent = P.track.title;
      med.setAttribute("aria-label", (P.playing ? "playing " : "paused ") + P.track.title);
      med.toggleAttribute("data-still", !P.playing);
    });
    med.addEventListener("contextmenu", function (e) {
      e.preventDefault();
      P.next();
    });
    med.addEventListener("mousedown", function (e) {
      if (e.button === 1) e.preventDefault();
    });
    med.addEventListener("auxclick", function (e) {
      if (e.button === 1) {
        e.preventDefault();
        P.toggle();
      }
    });
    var T =
      o.tray && tray(tr, { items: o.tray, root: o.root, pops: host, bar: host, onActivate: o.onActivate });
    /* the layout has no cell: a level says it when it changes */
    var li = 0;
    function layout(n) {
      li = (n + o.layouts.length) % o.layouts.length;
    }
    /* a running timer has its cell, and only then */
    TIMER.on(function (t) {
      if (!host.isConnected && host._was) return false;
      host._was = host.isConnected;
      foc.hidden = !t.live;
      foc.lastChild.textContent = t.text;
      foc.dataset.is = t.over ? "over" : t.running ? "" : "still";
      foc.setAttribute("aria-label", t.name + " " + t.text + (t.running ? "" : ", paused"));
    });
    var tp = el("div"),
      fr;
    tp.append(timerView());
    host.append(tp);
    fr = readout(foc, tp, host, { w: 348, hold: 1, mid: 1 });
    TIMER.on(function (t) {
      if (!t.live && fr.isOpen()) fr.close(true);
    });
    foc.addEventListener("auxclick", function (e) {
      if (e.button === 1) {
        e.preventDefault();
        TIMER.toggle();
      }
    });
    var x = workspaces(ws, {
        active: o.active || 1,
        occupied: o.occupied || [1, 2, 3, 5],
        count: o.count,
        onChange: function (n) {
          surge();
          o.onWorkspace && o.onWorkspace(n);
        },
      }),
      now = o.active || 1;
    /* scrolling: left half light, right half volume, the dots change workspace */
    var turn = 0;
    [
      [l, "light"],
      [r, "volume"],
    ].forEach(function (z) {
      z[0].addEventListener(
        "wheel",
        function (e) {
          if (e.target.closest(".hs-pop")) return;
          e.preventDefault();
          o.onLevel && o.onLevel(z[1], e.deltaY < 0 ? 0.05 : -0.05);
        },
        { passive: false },
      );
    });
    m.addEventListener(
      "wheel",
      function (e) {
        e.preventDefault();
        if (Date.now() - turn < 90) return;
        turn = Date.now();
        var n = clamp(now + (e.deltaY > 0 ? 1 : -1), 1, o.count || 8);
        if (n !== now) {
          now = n;
          x.pick(n);
        }
      },
      { passive: false },
    );
    /* autohide: a 2px edge brings the bar back over the windows. It stays while a side panel is open, because the panels stand on it */
    var edge = null,
      hides = false,
      tt = 0;
    function away() {
      clearTimeout(tt);
      if (hides)
        tt = setTimeout(function () {
          if (
            host.matches(":hover") ||
            edge.matches(":hover") ||
            (o.held && o.held()) ||
            (host._pops && (host._pops.pin || host._pops.cur))
          )
            return away();
          show(host, false);
          o.onShown && o.onShown(false);
        }, 350);
    }
    function autohide(v) {
      hides = v;
      if (!edge) {
        edge = el("div", "hs-edge");
        host.parentNode.append(edge);
        edge.addEventListener("pointerenter", function () {
          wake();
        });
        host.addEventListener("pointerenter", function () {
          clearTimeout(tt);
        });
        host.addEventListener("pointerleave", away);
      }
      edge.hidden = !v;
      if (!v) {
        clearTimeout(tt);
        show(host, true);
      } else away();
    }
    function wake() {
      if (!hides) return;
      clearTimeout(tt);
      show(host, true);
      o.onShown && o.onShown(true);
      away();
    }
    /* changing workspace sends a surge through the paint */
    function surge() {
      s1.surge(14);
      s2.surge(14);
    }
    function quiet(v) {
      st.firstChild.innerHTML = icon(v ? "quiet" : "bell");
    }
    quiet(false);
    function count(n, u) {
      cnt.textContent = n;
      cnt.hidden = !n;
      cnt.toggleAttribute("data-urgent", !!u);
    }
    count(o.notes == null ? 3 : o.notes, true);
    function rec(t) {
      rc.hidden = !t;
      rc.lastChild.textContent = t || "";
    }
    return {
      title: setTitle,
      count: count,
      surge: surge,
      rec: rec,
      quiet: quiet,
      layout: function () {
        layout(li + 1);
        o.onLayout && o.onLayout(o.layouts[li]);
      },
      autohide: autohide,
      wake: wake,
      media: mr,
      weather: wr,
      timer: fr,
      tray: T,
      pick: function (n, q) {
        surge();
        now = n;
        x.pick(n, q);
      },
    };
  }

  /* ── wallpaper ── */
  var FIELD = [
    "....\\.o.o\\..o",
    ".....oo/..o.o",
    "....o/o/.....",
    "o.\\./...o....",
    "...o.o.......",
    ".\\..o........",
    "..o..........",
  ];
  function wallpaper(host, o) {
    var now,
      img = null,
      fit = "screen",
      raf = 0;
    o = Object.assign({ root: host, x: 800, width: 320, mode: "slate" }, o);
    host.classList.add("hs-wall");
    var full = el("canvas", "full"),
      pic = el("canvas", "full"),
      col = el("div", "column"),
      a = el("canvas"),
      t = el("div", "hs-title"),
      b = el("canvas"),
      f = el("div"),
      g = el("div");
    col.style.cssText = "left:" + o.x + "px;width:" + o.width + "px";
    col.append(a, t, b);
    clock(t, "long");
    f.style.cssText = "position:absolute;left:" + (o.x + o.width + 10) + "px;top:300px";
    dots(f, FIELD, { pitch: 40 });
    g.style.cssText = "position:absolute;left:" + (o.x - 300) + "px;top:60px";
    clock(g, "dots");
    var base = [f, g, col],
      s = { screen: o.root, panel: col, eye: [0.62, 0.58], seed: 31 };
    host.append.apply(host, base.concat([full, pic]));
    var S = [swirl(a, s), swirl(b, s)],
      F = swirl(full, { screen: o.root, panel: host });
    pic.style.display = "none";
    /* a picture arrives in slats, over whatever was there. Once it stands, it costs nothing. */
    function lay(cv, X, Y, W, H, anim, late) {
      var d = Math.min(2, devicePixelRatio || 1),
        g = cv.getContext("2d"),
        w = cv.offsetWidth,
        h = cv.offsetHeight;
      if (!w || !h || !img) return null;
      if (!anim || cv.width !== Math.round(w * d) || cv.height !== Math.round(h * d)) {
        cv.width = Math.round(w * d);
        cv.height = Math.round(h * d);
      }
      var n = Math.max(1, Math.round(w / 64)),
        sw = w / n,
        T = Math.max(1, n - 1);
      return function (ms) {
        var all = true;
        g.setTransform(d, 0, 0, d, 0, 0);
        for (var i = 0; i < n; i++) {
          var p = anim ? clamp((ms - late - (i / T) * 420) / 380, 0, 1) : 1;
          if (p < 1) all = false;
          if (!p) continue;
          p = 1 - Math.pow(1 - p, 3);
          var hh = h * p;
          cover(g, img, i * sw, i % 2 ? h - hh : 0, sw + 1, hh, W, H, X, Y);
        }
        return all;
      };
    }
    function place(anim) {
      cancelAnimationFrame(raf);
      if (now !== "picture" || !img) return;
      anim = anim && !RM.matches;
      var c = fit === "column",
        W = host.offsetWidth,
        H = host.offsetHeight,
        L = c
          ? [a, b].map(function (cv, i) {
              return lay(cv, -col.offsetLeft - cv.offsetLeft, -cv.offsetTop, W, H, anim, i * 120);
            })
          : [lay(pic, 0, 0, W, H, anim, 0)];
      L = L.filter(Boolean);
      if (!anim)
        return L.forEach(function (f) {
          f(0);
        });
      var t0 = performance.now(),
        k = speed();
      (function step() {
        var ms = (performance.now() - t0) / k;
        if (
          L.filter(function (f) {
            return !f(ms);
          }).length
        )
          raf = requestAnimationFrame(step);
        else {
          if (!c) {
            full.style.display = "none";
            base.forEach(function (e) {
              e.style.visibility = "hidden";
            });
          }
          o.onSet && o.onSet();
        }
      })();
    }
    function mode(m, x) {
      var pics = m === "picture",
        c = false;
      if (pics) {
        img = (x && x.img) || img;
        fit = (x && x.fit) || fit;
        c = fit === "column";
        if (!img) return;
      } else if (m === now) return;
      var was = now;
      now = m;
      if (!pics || was !== "picture") {
        host.classList.remove("hs-play");
        if (!pics) {
          void host.offsetWidth;
          host.classList.add("hs-play");
        }
      }
      if (pics && !c && pic.style.display === "none") pic.width = pic.width;
      full.style.display = m === "swirl" || (pics && !c && was === "swirl") ? "block" : "none";
      pic.style.display = pics && !c ? "block" : "none";
      F.pause(m !== "swirl");
      S.forEach(function (x) {
        x.pause(m !== "slate");
      });
      var hid = m === "swirl";
      base.forEach(function (e) {
        e.style.visibility = hid ? "hidden" : "";
      });
      if (m === "slate") SW.last = 0;
      if (pics) place(true);
    }
    mode(o.mode);
    if (window.ResizeObserver)
      new ResizeObserver(function () {
        place(false);
      }).observe(host);
    return {
      mode: mode,
      get now() {
        return now;
      },
      get fit() {
        return fit;
      },
    };
  }
