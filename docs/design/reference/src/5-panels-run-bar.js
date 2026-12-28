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
      frame = o.bar || host,
      cur = null,
      pinned = null;
    host.classList.add("hs-vits");
    (o.show || ["cpu", "gpu", "bat"]).forEach(function (k) {
      var D = VDEF[k],
        b = el("button", "hs-cell hs-vit", "<span>" + k + "</span><b></b>"),
        cv = el("canvas"),
        pop = el("div", "hs-pop");
      b.append(cv);
      b.setAttribute("aria-expanded", "false");
      host.append(b);
      trace(cv, {
        mode: D.m,
        value: function () {
          return D.v(V);
        },
        cols: 15,
        rows: 6,
        pitch: 3,
      });
      pop.hidden = true;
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
        if (!pop.hidden)
          pop.querySelector("dl").innerHTML = D.s(V)
            .map(function (r) {
              return "<dt>" + r[0] + "</dt><dd>" + esc(r[1]) + "</dd>";
            })
            .join("");
      }
      function open() {
        if (cur && cur !== api) cur.close(true);
        cur = api;
        var r = b.getBoundingClientRect(),
          B = frame.getBoundingClientRect(),
          s = r.width / b.offsetWidth || 1;
        pop.style.left = clamp((r.left - B.left) / s, 6, frame.offsetWidth - 270) + "px";
        show(pop, true);
        b.setAttribute("aria-expanded", "true");
        upd();
      }
      var api = {
        close: function (f) {
          if (pinned === api && !f) return;
          if (pinned === api) pinned = null;
          if (cur === api) cur = null;
          show(pop, false);
          b.setAttribute("aria-expanded", "false");
        },
      };
      b.addEventListener("pointerenter", function (e) {
        if (e.pointerType !== "touch") open();
      });
      b.addEventListener("pointerleave", function () {
        api.close();
      });
      b.addEventListener("focus", function () {
        if (b.matches(":focus-visible")) open();
      });
      b.addEventListener("blur", function () {
        api.close(true);
      });
      b.addEventListener("click", function () {
        if (pinned === api) api.close(true);
        else {
          open();
          pinned = api;
        }
      });
      b.addEventListener("keydown", function (e) {
        if (e.key === "Escape") api.close(true);
      });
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
      app: "kitty",
      time: "15:58",
      title: "build failed",
      body: "hyprshell: 2 errors in bar.rs",
      urgent: true,
      action: "open log",
    },
    {
      app: "zen browser",
      time: "now",
      title: "tab still playing audio",
      body: "a muted tab has started making sound.",
    },
    { app: "transmission", time: "15:41", title: "download finished", body: "debian-13.iso, 628 MB" },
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
      box = el("section", "hs-sub hs-plate hs-plate--l"),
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
      body.append(h, w);
      list.forEach(function (n) {
        var r = el("div", "hs-dev"),
          b = el("button", "", "<span><b>" + esc(n) + "</b></span>");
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
  function agenda() {
    var P = plate("hs-gap hs-agenda"),
      tabs = el("div", "hs-atabs"),
      body = el("div", "hs-abody"),
      at = "calendar",
      off = 0,
      B = {},
      todo = [
        { t: "fix the two errors in bar.rs", d: 0 },
        { t: "call the dentist", d: 0 },
        { t: "sync the anki decks", d: 1 },
      ],
      T = { len: 25, left: 1500, iv: 0 };
    P.append(tabs, body);
    ["calendar", "to do", "timer"].forEach(function (n) {
      var b = el("button", "hs-menu-sm", n);
      b.addEventListener("click", function () {
        at = n;
        draw();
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
      var n = el("div", "hs-unit hs-clockface"),
        r = el("div", "hs-unit hs-pair"),
        go = el("button", "hs-menu-sm"),
        re = el("button", "hs-menu-sm", "reset"),
        c = choice("length", {
          options: ["25 min", "5 min", "15 min", "50 min"],
          index: Math.max(0, [25, 5, 15, 50].indexOf(T.len)),
          onChange: function (v) {
            T.len = parseInt(v, 10);
            stop();
            T.left = T.len * 60;
            p();
          },
        });
      function p() {
        n.textContent = ("0" + Math.floor(T.left / 60)).slice(-2) + ":" + ("0" + (T.left % 60)).slice(-2);
        go.textContent = T.iv ? "pause" : "start";
      }
      function stop() {
        clearInterval(T.iv);
        T.iv = 0;
      }
      T.p = p;
      go.addEventListener("click", function () {
        if (T.iv) stop();
        else {
          if (!T.left) T.left = T.len * 60;
          T.iv = setInterval(function () {
            T.left = Math.max(0, T.left - 1);
            if (!T.left) stop();
            T.p();
          }, 1000);
        }
        p();
      });
      re.addEventListener("click", function () {
        stop();
        T.left = T.len * 60;
        p();
      });
      r.append(go, re);
      body.append(n, c, r);
      p();
    }
    function draw() {
      Object.keys(B).forEach(function (k) {
        B[k].classList.toggle("hs-sel", k === at);
        B[k].setAttribute("aria-pressed", k === at);
      });
      body.innerHTML = "";
      (at === "calendar" ? cal : at === "to do" ? list : timer)();
    }
    draw();
    return P;
  }
  function controlPanel(host, o) {
    o = o || {};
    var notes = (o.notes || NOTES).slice(),
      body = side(host, "right", "control menu", o, 47),
      subs;
    var A = plate(
      "",
      slider("light", { value: 0.7, w: 194 }),
      slider("volume", { value: 0.6, w: 194 }),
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
    var sw = tile("swirl", {
      state: "per panel",
      act: function () {
        var k = Object.keys(MODES),
          n = k[(k.indexOf(sw._v) + 1) % 3];
        swirlMode(MODES[n]);
      },
    });
    sw._v = "per panel";
    modeSubs.push(function (m) {
      sw._v = Object.keys(MODES).filter(function (k) {
        return MODES[k] === m;
      })[0];
      sw.state(sw._v);
    });
    var wp = tile("wallpaper", {
      state: "slate",
      act: function () {
        wp._v = wp._v === "swirl" ? "slate" : "swirl";
        wp.state(wp._v);
        o.onWallpaper && o.onWallpaper(wp._v);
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
    var hush = false,
      quiet = tile("quiet", {
        icon: "quiet",
        onChange: function (v) {
          hush = v;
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
      line(nm, tile("awake", { icon: "cup", onChange: nope }), quiet),
      line(tile("mic", { icon: "mic", on: 1, onChange: nope }), co, sw, wp),
    );
    var head = el("div"),
      cap = el("span"),
      clr = el("button", "hs-menu-sm", "clear");
    head.style.cssText =
      "display:flex;align-items:center;justify-content:space-between;padding:12px 32px 8px 20px;min-height:52px;flex:none";
    clr.style.padding = "0 8px";
    head.append(cap, clr);
    var D2 = plate("hs-notes"),
      foot = el("div");
    foot.style.cssText =
      "flex:1 1 0;min-height:0;display:flex;align-items:center;padding:0 0 0 8px;overflow:hidden";
    var spot = el("div");
    foot.append(spot);
    fixture(host, spot, mark("emblem", 118));
    function draw() {
      D2.innerHTML = "";
      cap.className = notes.length ? "hs-head" : "hs-quiet";
      cap.textContent = notes.length
        ? notes.length + (notes.length > 1 ? " notifications" : " notification")
        : "nothing waiting";
      D2.hidden = clr.hidden = !notes.length;
      notes.forEach(function (n) {
        var a = el("article", "hs-note" + (n.urgent ? " hs-note--urgent" : "")),
          t = el(
            "div",
            "",
            '<div class="hs-from"><span class="hs-head">' +
              esc(n.app) +
              '</span><span class="hs-small hs-2">' +
              esc(n.time) +
              '</span></div><div class="hs-option">' +
              esc(n.title) +
              '</div><div class="hs-small">' +
              esc(n.body) +
              "</div>",
          );
        if (n.action) {
          var b = el("button", "hs-menu-sm", esc(n.action));
          b.addEventListener("click", function () {
            o.onAction && o.onAction(n);
          });
          b.style.padding = "3px 0 0";
          t.append(b);
        }
        a.append(
          t,
          cross("dismiss " + n.title, function () {
            notes.splice(notes.indexOf(n), 1);
            draw();
          }),
        );
        D2.append(a);
      });
      o.onCount &&
        o.onCount(
          notes.length,
          notes.some(function (n) {
            return n.urgent;
          }),
        );
    }
    clr.addEventListener("click", function () {
      notes = [];
      draw();
    });
    draw();
    plates(body, [A, L, head, D2, foot, agenda()]);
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
        var i = notes.indexOf(n);
        if (i >= 0) {
          notes.splice(i, 1);
          draw();
        }
      },
      quiet: function () {
        return hush;
      },
      back: function () {
        return subs.close();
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
    function drop(t, quick) {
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
      if (up.length >= o.max) {
        queue.push(n);
        return;
      }
      var e = el("article", "hs-toast"),
        b = el("div", "hs-toast-b hs-plate hs-plate--l"),
        c = el("div", "hs-toast-c"),
        cv = el("canvas"),
        t = { n: n, el: e };
      if (n.urgent) {
        e.classList.add("hs-note--urgent");
        e.setAttribute("role", "alert");
      }
      e.hidden = true;
      b.innerHTML =
        '<div class="hs-from hs-unit"><span class="hs-head">' +
        esc(n.app) +
        '</span><span class="hs-quiet-sm">' +
        esc(n.time || "now") +
        "</span></div>";
      var h = el("button", "hs-option hs-unit", esc(n.title));
      h.addEventListener("click", function () {
        o.onOpen && o.onOpen(n);
        drop(t);
      });
      b.append(h);
      if (n.body) b.append(el("div", "hs-small hs-unit hs-tbody", esc(n.body)));
      if (n.action) {
        var a = el("button", "hs-menu-sm", esc(n.action));
        a.addEventListener("click", function () {
          o.onAction && o.onAction(n);
          drop(t);
        });
        b.append(a);
      }
      b.append(
        cross("dismiss " + n.title, function () {
          o.onDismiss && o.onDismiss(n);
          drop(t);
        }),
      );
      if (!n.urgent) {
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
      c.append(cv);
      e.append(b, c);
      host.append(e);
      up.push(t);
      swirl(cv, { screen: o.root, panel: e, eye: [0.8, 0.4], seed: 61 + seed++ * 7, scale: 44 });
      show(e, true);
    }
    return {
      push: push,
      clear: function () {
        queue = [];
        up.slice().forEach(function (t) {
          drop(t);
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
      N = plate("hs-gap", nightRow()),
      foot = el("div"),
      rev = el("button", "hs-menu-sm", "revert to default"),
      back = el("button", "hs-menu-sm", "back");
    foot.style.cssText =
      "display:flex;flex-direction:column;align-items:flex-start;gap:8px;padding:18px 0 0 12px";
    rev.style.padding = back.style.padding = "4px 8px";
    foot.append(rev, back);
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
    return {
      pick: function (k) {
        key = k;
        idx = 0;
        pull();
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
      cap = el("div"),
      Q = el("div", "hs-plate hs-plate--r");
    cap.style.cssText = "padding:0 0 8px 32px;flex:none";
    cap.append(el("span", "hs-caption", "pick a question"));
    var T = el("div", "hs-thread"),
      F = el("form", "hs-plate hs-plate--r hs-field"),
      I = el("input", "hs-in"),
      S = el("button", "hs-menu-sm", "send");
    T.setAttribute("aria-live", "polite");
    S.type = "submit";
    I.placeholder = "ask anything";
    I.setAttribute("aria-label", "ask anything");
    S.hidden = true;
    I.addEventListener("input", function () {
      S.hidden = !I.value.trim();
    });
    F.append(I, S);
    var A = {
      "why is the fan loud?": function () {
        return (
          "cpu is at " +
          pct(V.cpu) +
          " and " +
          Math.round(V.ct) +
          " °C. the busiest process is " +
          V.top +
          " with " +
          V.topPct +
          "%. " +
          (V.ct > 70
            ? "that is warm enough for the fan to ramp up. closing it would help first."
            : "that is a normal range, so the fan should settle on its own.")
        );
      },
      "summarise my notifications": function () {
        var n = notes();
        return n.length
          ? n.length +
              " waiting. " +
              n
                .map(function (x) {
                  return x.app + ": " + x.title;
                })
                .join(". ") +
              "."
          : "nothing is waiting.";
      },
      "how do i float a window?": function () {
        return "hyprctl dispatch togglefloating does it for the focused window. bind it once and it is one key: bind = SUPER, V, togglefloating";
      },
    };
    var ghost = el("div");
    ghost.style.cssText = "margin:auto";
    T.append(ghost);
    var ant = fixture(host, ghost, mark("antenna", 104));
    function say(q) {
      q = q.trim();
      if (!q) return;
      if (ant) {
        var gone = ant;
        ant = null;
        unmosh(gone, function () {
          gone.remove();
        });
        ghost.remove();
      }
      var y = el("div", "hs-you"),
        a = el("div", "hs-quiet", "loading");
      y.textContent = q;
      setTimeout(function () {
        a.className = "hs-it";
        a.textContent = (
          A[q] ||
          function () {
            return "this preview only answers the three questions above. in the shell, this line goes to the assistant.";
          }
        )();
        T.scrollTop = T.scrollHeight;
      }, 1200);
      T.append(y, a);
      T.scrollTop = T.scrollHeight;
    }
    Object.keys(A).forEach(function (q) {
      var b = el("button", "hs-row hs-option");
      b.style.setProperty("grid-template-columns", "1fr");
      b.textContent = q;
      b.addEventListener("click", function () {
        say(q);
      });
      Q.append(b);
    });
    F.addEventListener("submit", function (e) {
      e.preventDefault();
      say(I.value);
      I.value = "";
      S.hidden = true;
    });
    plates(body, [cap, Q, T, F]);
    return {
      say: say,
      focus: function () {
        I.focus({ preventScroll: true });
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
    ["lock", "everything keeps running"],
    ["sleep", "windows stay where they are"],
    ["log out", "every window closes"],
    ["restart", "every window closes"],
    ["shut down", "unsaved work is lost"],
  ].map(function (a) {
    return { name: a[0], sub: a[1] };
  });
  function quitMenu(host, o) {
    o = o || {};
    host.classList.add("hs-card");
    var A = el("div", "hs-card-col"),
      c = el("canvas"),
      B = el("div", "hs-card-main", '<span class="hs-title">quit menu</span>'),
      l = el("div");
    A.append(c);
    B.append(l);
    host.append(A, B);
    swirl(c, { screen: o.root, panel: A, eye: [0.6, 0.45], seed: 5 });
    menu(l, QUIT, {
      onPick: function () {
        o.onClose && o.onClose();
      },
    });
    return {
      focus: function () {
        l.focus({ preventScroll: true });
      },
    };
  }

  /* ── bar: cells stand still. The sheet and the swirl behind them do the moving. ── */
  function bar(host, o) {
    o = Object.assign({ weather: "5 °C", media: "recording_2026-12-28", pacman: 12, aur: 3 }, o);
    var V = o.vitals || demoVitals(),
      g = function () {
        var d = el("div", "hs-g");
        return d;
      },
      l = g(),
      m = g(),
      r = g(),
      ttl = el("span", "hs-ttl"),
      med = el("span", "hs-cell hs-media", icon("note") + "<span>" + esc(o.media) + "</span>"),
      vit = el("div"),
      ws = el("nav"),
      tm = el(
        "span",
        "hs-cell",
        '<span class="hs-menu-xs" style="color:var(--ink);transform:translateY(1px)"></span><span class="hs-2"></span>',
      ),
      wx = el("span", "hs-cell", icon("cloud") + esc(o.weather)),
      up = el(
        "span",
        "hs-cell",
        "<span><b>" + o.pacman + "</b> pacman</span><hr><span><b>" + o.aur + "</b> aur</span>",
      ),
      st = el(
        "button",
        "hs-cell",
        icon("bell") + '<span class="hs-count"></span>' + icon("wired") + icon("bluetooth"),
      ),
      rc = el("button", "hs-cell hs-rec", icon("camera") + "<b></b>"),
      c1 = el("canvas", "hs-bar-sw"),
      c2 = el("canvas", "hs-bar-sw"),
      bg = el("div", "hs-bar-bg"),
      cnt = st.querySelector(".hs-count");
    host.classList.add("hs-bar");
    med.title = o.media;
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
    r.append(rc, tm, wx, c2, up, st);
    host.append(bg, l, m, r);
    var so = { screen: o.root, panel: host, scale: 74 },
      s1 = swirl(c1, Object.assign({ eye: [0.2, 0.4], seed: 18 }, so)),
      s2 = swirl(c2, Object.assign({ eye: [0.72, 0.6], seed: 39 }, so));
    vitals(vit, V, { pops: host, bar: host, show: o.show });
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
    var x = workspaces(ws, {
      active: o.active || 1,
      occupied: o.occupied || [1, 2, 3, 5],
      count: o.count,
      onChange: function (n) {
        surge();
        o.onWorkspace && o.onWorkspace(n);
      },
    });
    /* changing workspace sends a surge through the paint */
    function surge() {
      s1.surge(14);
      s2.surge(14);
    }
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
      pick: function (n, q) {
        surge();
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
    var now;
    o = Object.assign({ root: host, x: 800, width: 320, mode: "slate" }, o);
    host.classList.add("hs-wall");
    var full = el("canvas", "full"),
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
    host.append.apply(host, base.concat([full]));
    var S = [swirl(a, s), swirl(b, s)],
      F = swirl(full, { screen: o.root, panel: host });
    function mode(m) {
      if (m === now) return;
      now = m;
      host.classList.remove("hs-play");
      void host.offsetWidth;
      host.classList.add("hs-play");
      full.style.display = m === "swirl" ? "block" : "none";
      F.pause(m !== "swirl");
      S.forEach(function (x) {
        x.pause(m === "swirl");
      });
      base.forEach(function (e) {
        e.style.visibility = m === "swirl" ? "hidden" : "";
      });
    }
    mode(o.mode);
    return { mode: mode };
  }
