  /* ── snip: pick a part of the frozen screen, for a picture or a video ──
   A click takes the detected box, a drag draws your own. The box is what you get:
   every border lies outside it, so nothing of this layer ends up in the result. */
  var SURF = [
    [".hs-wall", 0, "wallpaper"],
    [".hs-win", 1, "window"],
    [".hs-side", 2, "menu"],
    [".hs-toast", 3, "notification"],
    [".hs-run-top", 4, "run"],
    [".hs-run-ws", 4, "workspaces"],
    [".hs-run-list", 4, "matches"],
    [".hs-card", 4, "quit menu"],
    [".hs-bar", 5, "bar"],
    [".hs-float", 6, "tool"],
    [".hs-gtabs", 6, "game menu"],
  ];
  function snip(host, o) {
    o = Object.assign({ tip: 1400 }, o);
    var root = o.root || host.parentNode,
      kind = "snip",
      phase = "",
      at = [0, 0],
      S = [],
      stack = [],
      depth = 0,
      key = null,
      drag = null,
      box = null,
      tipT = 0,
      opened = 0,
      t0 = 0,
      iv = 0;
    host.classList.add("hs-snip");
    host.hidden = true;
    host.setAttribute("role", "dialog");
    var boxes = el("div"),
      f = el("div", "hs-snip-f"),
      name = el("div", "hs-snip-n"),
      tag = el("div", "hs-snip-tag"),
      ic = el("span"),
      tip = el("div", "hs-snip-tip", "<span></span>"),
      hud = el("div", "hs-snip-hud", icon("camera") + '<span class="hs-head"></span>'),
      stop = el("button", "hs-menu-sm", "stop"),
      flash = el("div", "hs-snip-flash"),
      say = tip.firstChild;
    tag.append(ic, tip);
    hud.append(stop);
    hud.hidden = flash.hidden = true;
    ["t", "b", "l", "r"].forEach(function (s, i) {
      var c = el("canvas", "hs-snip-" + s);
      f.append(c);
      swirl(c, { screen: root, panel: host, eye: [0.5, 0.5], seed: 91, scale: 78 });
    });
    host.append(boxes, f, name, hud, tag, flash);
    host.setAttribute("aria-live", "polite");
    function scale() {
      return root.getBoundingClientRect().width / root.offsetWidth || 1;
    }
    function rect(r) {
      var R = root.getBoundingClientRect(),
        k = scale(),
        x = Math.max(0, (r.left - R.left) / k),
        y = Math.max(0, (r.top - R.top) / k);
      return {
        x: Math.round(x),
        y: Math.round(y),
        w: Math.round(Math.min(root.offsetWidth, (r.right - R.left) / k) - x),
        h: Math.round(Math.min(root.offsetHeight, (r.bottom - R.top) / k) - y),
      };
    }
    /* what the shell gets from Hyprland (windows, layers) and from the frozen picture (content) */
    function lines(w) {
      var g = document.createRange(),
        out = [],
        cur;
      g.selectNodeContents(w);
      var L = [].map
        .call(g.getClientRects(), rect)
        .filter(function (r) {
          return r.w > 3 && r.h > 3 && r.h < 60;
        })
        .sort(function (a, b) {
          return a.y - b.y || a.x - b.x;
        });
      L.forEach(function (r) {
        if (cur && r.y - (cur.y + cur.h) < 14) {
          var x = Math.min(cur.x, r.x),
            y = Math.min(cur.y, r.y);
          cur.w = Math.max(cur.x + cur.w, r.x + r.w) - x;
          cur.h = Math.max(cur.y + cur.h, r.y + r.h) - y;
          cur.x = x;
          cur.y = y;
        } else out.push((cur = Object.assign({ name: "text" }, r)));
      });
      return out.map(function (r) {
        return { name: r.name, x: r.x - 8, y: r.y - 6, w: r.w + 16, h: r.h + 12 };
      });
    }
    function look() {
      if (o.targets) return o.targets();
      var out = [];
      SURF.forEach(function (s) {
        [].forEach.call(root.querySelectorAll(s[0]), function (e) {
          if (!e.offsetWidth || !e.offsetHeight || e._out || e.closest("[hidden]") || host.contains(e))
            return;
          var b = rect(e.getBoundingClientRect());
          if (b.w < 8 || b.h < 8) return;
          b.name =
            s[2] === "window" || s[2] === "tool"
              ? e.getAttribute("aria-label") || s[2]
              : s[2] === "menu"
                ? (e.querySelector(".hs-title") || {}).textContent || s[2]
                : s[2];
          b.z = s[1];
          b.kids =
            s[1] === 1
              ? lines(e)
              : [].filter
                  .call(
                    e.querySelectorAll(
                      s[1] === 0
                        ? ".column > *, .hs-dots"
                        : ".hs-plate:not(.hs-sub), .hs-note, .hs-sub, .hs-sec, .hs-cell, .hs-ws, .hs-run-ws > button",
                    ),
                    function (q) {
                      return q.offsetWidth !== 0 && !q.closest("[hidden]");
                    },
                  )
                  .map(function (q) {
                    var r = rect(q.getBoundingClientRect()),
                      c = q.parentNode.closest(".hs-notes, .hs-thread"),
                      v = c && rect(c.getBoundingClientRect());
                    if (v) {
                      var y2 = Math.min(r.y + r.h, v.y + v.h);
                      r.y = Math.max(r.y, v.y);
                      r.h = y2 - r.y;
                    }
                    r.name = q.classList.contains("hs-note")
                      ? "notification"
                      : s[1] === 0
                        ? q.closest(".hs-dots")
                          ? "dots"
                          : q.tagName === "CANVAS"
                            ? "swirl"
                            : "date"
                        : s[1] === 5
                          ? "cell"
                          : "part";
                    return r;
                  })
                  .filter(function (r) {
                    return r.w > 20 && r.h > 14 && r.w * r.h < b.w * b.h * 0.94;
                  });
          out.push(b);
        });
      });
      /* what a window hides is not offered */
      out.forEach(function (b) {
        if (!b.z)
          b.kids = b.kids.filter(function (r) {
            return (
              out.reduce(function (n, c) {
                return c.z
                  ? n +
                      Math.max(0, Math.min(r.x + r.w, c.x + c.w) - Math.max(r.x, c.x)) *
                        Math.max(0, Math.min(r.y + r.h, c.y + c.h) - Math.max(r.y, c.y))
                  : n;
              }, 0) <
              area(r) * 0.6
            );
          });
      });
      return out;
    }
    function inside(b, p) {
      return p[0] >= b.x && p[1] >= b.y && p[0] <= b.x + b.w && p[1] <= b.y + b.h;
    }
    function area(b) {
      return b.w * b.h;
    }
    function aim() {
      var top = S.filter(function (b) {
        return inside(b, at);
      }).sort(function (a, b) {
        return b.z - a.z || area(a) - area(b);
      })[0];
      stack = top
        ? top.kids
            .filter(function (b) {
              return inside(b, at);
            })
            .sort(function (a, b) {
              return area(a) - area(b);
            })
            .concat(top.z ? [top] : [])
        : [];
      stack.top = top;
      return stack[Math.min(depth, stack.length - 1)] || null;
    }
    function put(e, b) {
      e.style.cssText = "left:" + b.x + "px;top:" + b.y + "px;width:" + b.w + "px;height:" + b.h + "px";
    }
    function edges(b) {
      var W = root.offsetWidth,
        H = root.offsetHeight;
      [
        ["et", b.y < 11],
        ["eb", b.y + b.h > H - 11],
        ["el", b.x < 11],
        ["er", b.x + b.w > W - 11],
      ].forEach(function (x) {
        f.classList.toggle(x[0], x[1]);
      });
    }
    function size(b) {
      return Math.round(b.w) + " × " + Math.round(b.h);
    }
    function draw() {
      var own = drag && drag.on,
        t = own ? null : key || aim();
      box = own
        ? {
            x: Math.min(drag.x, at[0]),
            y: Math.min(drag.y, at[1]),
            w: Math.abs(at[0] - drag.x),
            h: Math.abs(at[1] - drag.y),
          }
        : t;
      put(f, box || { x: at[0], y: at[1], w: 0, h: 0 });
      f.className = "hs-snip-f" + (own || (drag && box) ? " own" : box ? " hit" : " none");
      if (box) edges(box);
      name.hidden = !t;
      if (t) {
        name.innerHTML =
          '<span class="hs-head">' +
          esc(t.name) +
          '</span><span class="hs-small hs-2">' +
          size(t) +
          "</span>";
        var up = t.y > 40,
          low = !up && t.y + t.h + 40 < root.offsetHeight;
        name.className = "hs-snip-n" + (up ? "" : " in");
        name.style.left =
          Math.max(0, Math.min(up || low ? t.x - 3 : t.x, root.offsetWidth - name.offsetWidth)) + "px";
        name.style.top = (up ? t.y - 35 : low ? t.y + t.h + 3 : t.y) + "px";
      }
      var kids = (stack.top || { kids: [] }).kids;
      boxes.innerHTML = "";
      if (!own)
        S.filter(function (b) {
          return b.z;
        })
          .concat(kids)
          .forEach(function (b, i) {
            if (b === t) return;
            var e = el("i", kids.indexOf(b) >= 0 ? "kid" : "");
            put(e, b);
            boxes.append(e);
          });
      if (own) {
        say.textContent = size(box);
        tag.classList.add("open");
      }
      move();
    }
    function move() {
      var W = root.offsetWidth,
        H = root.offsetHeight,
        w = tag.offsetWidth,
        h = tag.offsetHeight,
        p = key ? [key.x + key.w, key.y + key.h] : at,
        fx = p[0] + 14 + w > W,
        fy = p[1] + 14 + h > H;
      tag.classList.toggle("fx", fx);
      tag.classList.toggle("fy", fy);
      var x = fx ? p[0] - 14 - w : p[0] + 14,
        y = fy ? p[1] - 14 - h : p[1] + 14;
      if (!name.hidden) {
        var nx = name.offsetLeft,
          ny = name.offsetTop,
          nw = name.offsetWidth,
          nh = name.offsetHeight;
        if (x < nx + nw + 6 && x + w > nx - 6 && y < ny + nh + 6 && y + h > ny - 6)
          x = nx + nw + 12 + w < W ? nx + nw + 12 : nx - w - 12;
      }
      tag.style.left = x + "px";
      tag.style.top = y + "px";
    }
    /* the tag: icon first, a tip for a moment, then only the icon */
    var K = function (k, t) {
        return "<b>" + k + "</b> " + t;
      },
      TIPS = { snip: [[K("lmb", "snip"), K("rmb", "edit")]], record: [[K("lmb", "record")]] },
      MORE = [
        K("scroll", "bigger or smaller box"),
        K("space", "whole screen"),
        K("tab", "picture or video"),
        K("h j k l", "next box"),
      ];
    function hint() {
      clearTimeout(tipT);
      var q = [TIPS[kind][0].join("&ensp; "), MORE[opened++ % MORE.length]];
      (function next() {
        if (phase !== "pick") return;
        if (!q.length) {
          tag.classList.remove("open");
          return;
        }
        if (!(drag && drag.on)) {
          say.innerHTML = q.shift();
          tag.classList.add("open");
          move();
        }
        tipT = setTimeout(next, o.tip);
      })();
    }
    function mode(k) {
      kind = k;
      ic.innerHTML = icon(k === "record" ? "camera" : "scissors");
      host.setAttribute(
        "aria-label",
        k === "record" ? "record a part of the screen" : "snip a part of the screen",
      );
      hint();
    }
    function hold(on) {
      SW.hold = on ? host : null;
      root.classList.toggle("hs-frozen", on);
      swKick();
      if (!on && !trT) trTick();
    }
    function open(k, p) {
      if (phase === "rec") return end();
      if (phase) return k && k !== kind ? mode(k) : close();
      if (p) at = p;
      phase = "pick";
      S = look();
      depth = 0;
      key = drag = null;
      host.hidden = false;
      host.classList.remove("rec");
      hud.hidden = flash.hidden = true;
      tag.hidden = boxes.hidden = false;
      hold(true);
      mode(k || "snip");
      draw();
    }
    function close() {
      if (!phase) return;
      phase = "";
      clearTimeout(tipT);
      hold(false);
      host.hidden = true;
    }
    function take(b, how) {
      if (!b || b.w < 4 || b.h < 4) {
        drag = null;
        return draw();
      }
      b = { x: b.x, y: b.y, w: b.w, h: b.h, name: b.name };
      clearTimeout(tipT);
      tag.hidden = name.hidden = boxes.hidden = true;
      hold(false);
      if (kind === "record") return begin(b);
      phase = "";
      put(flash, b);
      flash.hidden = false;
      f.className = "hs-snip-f none";
      put(f, { x: b.x, y: b.y, w: 0, h: 0 });
      host.classList.add("rec");
      setTimeout(
        function () {
          if (!phase) {
            host.hidden = true;
            flash.hidden = true;
          }
        },
        RM.matches ? 0 : 220,
      );
      o.onShot && o.onShot(b, how);
    }
    function clockOf() {
      var s = Math.round((Date.now() - t0) / 1000),
        z = function (n) {
          return ("0" + n).slice(-2);
        };
      return z(Math.floor(s / 60)) + ":" + z(s % 60);
    }
    function begin(b) {
      phase = "rec";
      host.classList.add("rec");
      box = b;
      put(f, b);
      f.className = "hs-snip-f own";
      edges(b);
      t0 = Date.now();
      var tick = function () {
        hud.children[1].textContent = clockOf();
        o.onTime && o.onTime(clockOf());
      };
      tick();
      clearInterval(iv);
      iv = setInterval(tick, 1000);
      var H = root.offsetHeight,
        below = b.y + b.h + 60 < H,
        above = b.y > 60;
      hud.hidden = !below && !above;
      hud.className = "hs-snip-hud" + (below ? "" : " up");
      if (!hud.hidden) {
        hud.style.top = (below ? b.y + b.h + 11 : b.y - 11 - hud.offsetHeight) + "px";
        hud.style.left = Math.max(0, b.x + b.w - hud.offsetWidth + 11) + "px";
      }
      o.onRecord && o.onRecord(b);
    }
    function end() {
      if (phase !== "rec") return;
      var t = clockOf();
      clearInterval(iv);
      phase = "";
      host.hidden = true;
      hud.hidden = true;
      o.onTime && o.onTime(null);
      o.onStop && o.onStop(box, t);
    }
    stop.addEventListener("click", end);
    /* hands */
    function where(e) {
      var R = root.getBoundingClientRect(),
        k = scale();
      at = [
        clamp(Math.round((e.clientX - R.left) / k), 0, root.offsetWidth),
        clamp(Math.round((e.clientY - R.top) / k), 0, root.offsetHeight),
      ];
    }
    document.addEventListener(
      "pointermove",
      function (e) {
        if (phase === "rec") return;
        var had = at;
        where(e);
        if (phase !== "pick" || (had[0] === at[0] && had[1] === at[1])) return;
        key = null;
        if (drag && !drag.on && Math.hypot(at[0] - drag.x, at[1] - drag.y) > 4) drag.on = true;
        if (!drag) {
          var top = stack.top;
          draw();
          if (stack.top !== top) {
            depth = 0;
            draw();
          }
        } else draw();
      },
      { passive: true },
    );
    host.addEventListener("pointerdown", function (e) {
      if (phase !== "pick" || e.button === 1) return;
      e.preventDefault();
      host.setPointerCapture(e.pointerId);
      where(e);
      drag = { x: at[0], y: at[1], on: false, how: e.button === 2 ? "edit" : "copy" };
      draw();
    });
    host.addEventListener("pointerup", function (e) {
      if (phase !== "pick" || !drag) return;
      where(e);
      var how = drag.how;
      if (drag.on) draw();
      var b = box;
      drag = null;
      if (b) take(b, how);
      else draw();
    });
    host.addEventListener("pointercancel", function () {
      drag = null;
      if (phase === "pick") draw();
    });
    host.addEventListener("contextmenu", function (e) {
      e.preventDefault();
    });
    host.addEventListener(
      "wheel",
      function (e) {
        if (phase !== "pick") return;
        e.preventDefault();
        if (Math.abs(e.deltaY) < 1) return;
        key = null;
        depth = clamp(
          Math.min(depth, stack.length - 1) + (e.deltaY < 0 ? 1 : -1),
          0,
          Math.max(0, stack.length - 1),
        );
        draw();
      },
      { passive: false },
    );
    var DIR = {
      h: [-1, 0],
      j: [0, 1],
      k: [0, -1],
      l: [1, 0],
      ArrowLeft: [-1, 0],
      ArrowDown: [0, 1],
      ArrowUp: [0, -1],
      ArrowRight: [1, 0],
    };
    function go(d) {
      var c = key || box || { x: at[0], y: at[1], w: 0, h: 0 },
        cx = c.x + c.w / 2,
        cy = c.y + c.h / 2,
        best = null,
        bd = 1e9;
      S.forEach(function (s) {
        (s.z ? [s] : []).concat(s.z === 5 && stack.top !== s ? [] : s.kids).forEach(function (b) {
          if (b === c) return;
          var dx = b.x + b.w / 2 - cx,
            dy = b.y + b.h / 2 - cy,
            a = dx * d[0] + dy * d[1],
            q = Math.abs(dx * d[1]) + Math.abs(dy * d[0]);
          if (a < 6 || q > a * 2.4) return;
          if (a + q * 2 < bd) {
            bd = a + q * 2;
            best = b;
          }
        });
      });
      if (best) {
        key = best;
        stack.top = S.filter(function (s) {
          return s === best || s.kids.indexOf(best) >= 0;
        })[0];
        draw();
      }
    }
    addEventListener(
      "keydown",
      function (e) {
        if (phase !== "pick") return;
        var k = e.key;
        e.stopImmediatePropagation();
        if (e.ctrlKey || e.metaKey || e.altKey) return;
        e.preventDefault();
        if (k === "Escape") close();
        else if (k === "Tab") {
          mode(kind === "snip" ? "record" : "snip");
          draw();
        } else if (k === " ")
          take({ x: 0, y: 0, w: root.offsetWidth, h: root.offsetHeight, name: "screen" }, "copy");
        else if (k === "Enter" || k === "e") take(box, k === "e" ? "edit" : "copy");
        else if (DIR[k]) go(DIR[k]);
      },
      true,
    );
    return {
      open: open,
      close: close,
      stop: end,
      state: function () {
        return phase;
      },
      size: size,
    };
  }
  var MARKS = /*MARKS*/ {};
  window.HyprSlate = {
    theme: theme,
    swirl: swirl,
    swirlMode: swirlMode,
    swirlLoad: function () {
      return SW.count;
    },
    show: show,
    isOpen: isOpen,
    dots: dots,
    digits: digits,
    trace: trace,
    vitals: vitals,
    levelOf: levelOf,
    demoVitals: demoVitals,
    toggle: toggle,
    tile: tile,
    agenda: agenda,
    toasts: toasts,
    snip: snip,
    choice: choice,
    slider: slider,
    cross: cross,
    mark: mark,
    mosh: mosh,
    unmosh: unmosh,
    icon: icon,
    demoSystem: demoSystem,
    systemPanel: systemPanel,
    gameMenu: gameMenu,
    menu: menu,
    workspaces: workspaces,
    clock: clock,
    controlPanel: controlPanel,
    colorPanel: colorPanel,
    askPanel: askPanel,
    run: run,
    quitMenu: quitMenu,
    bar: bar,
    wallpaper: wallpaper,
    contrast: contrast,
    token: token,
    Desktop: wallpaper,
    Bar: bar,
    Run: run,
    ControlPanel: controlPanel,
    ColorPanel: colorPanel,
    AskPanel: askPanel,
    Swirl: swirl,
    Vitals: vitals,
    Workspaces: workspaces,
    Options: toggle,
    MenuList: menu,
    Dots: dots,
    GameMenu: gameMenu,
    System: systemPanel,
    Marks: mark,
    Notifications: toasts,
    Snip: snip,
  };
  if (ROOT.dataset.theme === "night") TH.mode = "night";
  applyTheme(true);
})();
