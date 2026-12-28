  /* ── controls ── */
  var LINK =
    '<svg class="hs-link" width="30" height="14" viewBox="0 0 30 14" aria-hidden="true"><circle cx="7" cy="7" r="6"/><circle cx="23" cy="7" r="6"/><path d="M7 1Q15 6 23 1V13Q15 8 7 13Z"/></svg>';
  function toggle(label, o) {
    var b = el(
        "button",
        "hs-row hs-option",
        "<span>" + esc(label) + '</span><span class="hs-val">' + LINK + "<span></span></span>",
      ),
      t = b.querySelector(".hs-val span"),
      on = !!o.on;
    function p() {
      b.setAttribute("aria-pressed", on);
      t.textContent = on ? o.state || "on" : "off";
    }
    b.addEventListener("click", function () {
      on = !on;
      p();
      o.onChange && o.onChange(on);
    });
    b.set = function (v) {
      on = !!v;
      p();
    };
    p();
    return b;
  }
  function choice(label, o) {
    var i = o.index || 0,
      b = el("button", "hs-row hs-option", "<span>" + esc(label) + '</span><span class="hs-val"></span>'),
      v = b.querySelector(".hs-val");
    function set(n) {
      i = (n + o.options.length) % o.options.length;
      v.textContent = o.options[i];
      o.onChange && o.onChange(o.options[i], i);
    }
    v.textContent = o.options[i];
    b.set = function (x) {
      i = Math.max(0, o.options.indexOf(x));
      v.textContent = o.options[i];
    };
    b.addEventListener("click", function () {
      set(i + 1);
    });
    b.addEventListener("keydown", function (e) {
      if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
        e.preventDefault();
        set(i + (e.key === "ArrowRight" ? 1 : -1));
      }
    });
    return b;
  }
  /* -------0------- as in the options menu */
  function slider(label, o) {
    var DW = o.w || 134,
      N = Math.round((DW - 6) / 9.85) + 1,
      sp = (DW - 6) / (N - 1),
      fmt = o.format || pct,
      st = o.steps || 20,
      v = o.value,
      row = el("div", "hs-row hs-option", "<span>" + esc(label) + "</span>"),
      d = el("div", "hs-dash"),
      k = el("b"),
      i,
      seg = [],
      out = el("span", "hs-small hs-2");
    if (o.w) {
      row.classList.add("hs-row--wide");
      d.style.setProperty("width", DW + "px", "important");
    } else row.firstChild.append(" ", out);
    row.style.minHeight = "32px";
    for (i = 0; i < N; i++) {
      var s = el("i");
      seg.push(s);
      d.append(s);
    }
    d.append(k);
    d.tabIndex = 0;
    d.setAttribute("role", "slider");
    d.setAttribute("aria-label", label);
    d.setAttribute("aria-valuemin", 0);
    d.setAttribute("aria-valuemax", 100);
    row.append(d);
    if (o.w) row.append(out);
    function set(x, quiet) {
      v = clamp(Math.round(x * st) / st, 0, 1);
      var kx = v * (DW - 10);
      seg.forEach(function (s, j) {
        var x0 = j * sp,
          l = x0 < kx - 3;
        s.className = l ? "on" : "";
        s.style.left = x0 + "px";
        s.style.visibility = x0 + 6 > kx - 1 && x0 < kx + 11 ? "hidden" : "";
      });
      k.style.left = kx + "px";
      d.setAttribute("aria-valuenow", Math.round(v * 100));
      d.setAttribute("aria-valuetext", fmt(v));
      out.textContent = fmt(v);
      if (!quiet) o.onChange && o.onChange(v);
    }
    function at(e) {
      var r = d.getBoundingClientRect();
      set((e.clientX - r.left) / r.width);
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
        set(v + (e.deltaY < 0 ? 1 : -1) / Math.min(st, 50));
      },
      { passive: false },
    );
    d.addEventListener("keydown", function (e) {
      var s = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
      if (s) {
        e.preventDefault();
        set(v + s / Math.min(st, 50));
      }
    });
    set(v, true);
    row.set = set;
    return row;
  }
  function cross(label, fn) {
    var b = el(
      "button",
      "hs-x",
      '<svg width="17" height="17" viewBox="0 0 17 17"><path d="M4 0L8.5 4.5L13 0L17 4L12.5 8.5L17 13L13 17L8.5 12.5L4 17L0 13L4.5 8.5L0 4Z"/></svg>',
    );
    b.setAttribute("aria-label", label);
    b.addEventListener("click", fn);
    return b;
  }
  function mark(name, w) {
    var m = MARKS[name],
      b = el("span", "hs-markbox"),
      h = Math.round((w * m[1]) / m[0]);
    b.innerHTML =
      '<svg class="hs-mark" aria-hidden="true" viewBox="0 0 ' +
      m[0] +
      " " +
      m[1] +
      '" width="' +
      w +
      '" height="' +
      h +
      '"><path fill-rule="evenodd" d="' +
      m[2] +
      '"/></svg>';
    b._m = { m: m, w: w, h: h };
    return b;
  }
  /* Datamosh. The picture has lost its keyframe: blocks of the last frame are
   dragged along motion vectors and smear, slices arrive in red or cyan, and
   correct blocks land one by one until it holds. Over it all the color channels
   are out of register: red pulled left, cyan pulled right, closing to nothing.
   A mark is a fixture. It arrives and leaves on the spot, and either can cut the
   other short: both work on the same buffer, from whatever it holds. */
  var R = Math.random;
  function tape(b) {
    if (b._s) return b._s;
    var q = b._m,
      P = 60,
      W = q.w + P * 2,
      H = q.h + P * 2,
      k = q.w / q.m[0],
      path = new Path2D(q.m[2]),
      S = {
        p: 0,
        n: 0,
        W: W,
        H: H,
        bw: Math.max(8, Math.round(W / 15)),
        bh: Math.max(6, Math.round(H / 20)),
        vec: [],
      };
    function sheet() {
      var c = el("canvas");
      c.width = W;
      c.height = H;
      return c;
    }
    function ink(c) {
      var x = sheet(),
        g = x.getContext("2d");
      g.translate(P, P);
      g.scale(k, k);
      g.fillStyle = c;
      g.fill(path, "evenodd");
      return x;
    }
    S.cv = sheet();
    S.out = S.cv.getContext("2d");
    S.buf = sheet();
    S.cx = S.buf.getContext("2d");
    S.prev = sheet();
    S.px = S.prev.getContext("2d");
    S.tint = sheet();
    S.tx = S.tint.getContext("2d");
    S.good = ink(token("accent"));
    S.bad = ["glitch-red", "glitch-cyan"].map(function (t) {
      return ink(token(t));
    });
    S.cv.style.cssText =
      "position:absolute;left:" +
      -P +
      "px;top:" +
      -P +
      "px;width:" +
      W +
      "px;height:" +
      H +
      "px;pointer-events:none";
    b.append(S.cv);
    b.firstChild.style.visibility = "hidden";
    return (b._s = S);
  }
  function untape(b, shown) {
    clearTimeout(b._t);
    if (b._s) b._s.cv.remove();
    b._s = null;
    b.firstChild.style.visibility = shown ? "" : "hidden";
  }
  function slice(S, src, y, h, dx) {
    S.cx.drawImage(src, 0, y, S.W, h, dx, y, S.W, h);
  }
  function smear(S, left, keep, wipe) {
    var W = S.W,
      H = S.H,
      cx = S.cx,
      v = 0;
    if (S.n++ % 5 === 0 || wipe) {
      S.vec = [];
      for (var i = 0; i < 400; i++)
        S.vec.push(R() < 0.55 * left + 0.1 ? [(R() - 0.5) * 46 * left, (R() - 0.35) * 16 * left] : [0, 0]);
    }
    S.px.clearRect(0, 0, W, H);
    S.px.drawImage(S.buf, 0, 0);
    for (var y = 0; y < H; y += S.bh)
      for (var x = 0; x < W; x += S.bw) {
        var m = S.vec[v++ % 400];
        if (R() < wipe) cx.clearRect(x, y, S.bw, S.bh);
        else if (R() < keep) {
          cx.clearRect(x, y, S.bw, S.bh);
          cx.drawImage(S.good, x, y, S.bw, S.bh, x, y, S.bw, S.bh);
        } else if (m[0] || m[1]) cx.drawImage(S.prev, x - m[0], y - m[1], S.bw, S.bh, x, y, S.bw, S.bh);
      }
  }
  /* red and cyan copies of the frame, each band shifted by its own amount, under the frame itself */
  function split(S, left) {
    var W = S.W,
      H = S.H,
      base = 2 + 15 * Math.pow(left, 0.8),
      bands = [];
    for (var y = 0; y < H;) {
      var h = 8 + R() * 34;
      bands.push([y, h, base * (0.6 + R() * 0.8) * (R() < 0.16 * left ? 2.4 : 1)]);
      y += h;
    }
    S.out.clearRect(0, 0, W, H);
    [
      ["glitch-red", -1],
      ["glitch-cyan", 1],
    ].forEach(function (c) {
      S.tx.globalCompositeOperation = "copy";
      S.tx.drawImage(S.buf, 0, 0);
      S.tx.globalCompositeOperation = "source-in";
      S.tx.fillStyle = token(c[0]);
      S.tx.fillRect(0, 0, W, H);
      bands.forEach(function (b) {
        S.out.drawImage(S.tint, 0, b[0], W, b[1], c[1] * b[2], b[0], W, b[1]);
      });
    });
    S.out.drawImage(S.buf, 0, 0);
  }
  /* arrive: 30 frames, about 1 s */
  function mosh(b, wait) {
    if (!b._m) return;
    if (RM.matches) return untape(b, true);
    clearTimeout(b._t);
    var S = b._s,
      fresh = !S;
    if (fresh) S = tape(b);
    function step() {
      var left = 1 - S.p;
      smear(S, left, Math.pow(S.p, 1.4) * 0.55, 0);
      for (var s = 0, c = Math.round(5 * left * left + R() * 1.4); s < c; s++) {
        var y = R() * S.H,
          h = 3 + R() * 16;
        if (R() < 0.5) S.cx.clearRect(0, y, S.W, h);
        slice(S, R() < 0.4 + S.p * 0.4 ? S.good : S.bad[R() < 0.5 ? 0 : 1], y, h, (R() - 0.5) * 60 * left);
      }
      split(S, left);
      S.p += 1 / 30;
      if (S.p <= 1.01) b._t = setTimeout(step, 34 * speed());
      else untape(b, true);
    }
    b._t = setTimeout(
      function () {
        if (fresh)
          for (var i = 0; i < 9; i++) slice(S, S.bad[i % 2], R() * S.H, 4 + R() * 22, (R() - 0.5) * 90);
        step();
      },
      fresh ? (wait || 0) * speed() : 0,
    );
  }
  /* leave: 4 frames, about 0.1 s, on the spot */
  function unmosh(b, done) {
    if (!b._m) return;
    clearTimeout(b._t);
    if (RM.matches || (!b._s && b.firstChild.style.visibility === "hidden")) {
      untape(b, false);
      return done && done();
    }
    var S = b._s;
    if (!S) {
      S = tape(b);
      S.cx.drawImage(S.good, 0, 0);
      S.p = 1;
    }
    var n = 0;
    (function step() {
      if (n === 4) {
        untape(b, false);
        return done && done();
      }
      n++;
      S.p = Math.max(0, S.p - 0.25);
      smear(S, 0.3 + n * 0.12, 0, 0.16 + n * 0.14);
      split(S, n / 5);
      b._t = setTimeout(step, 25 * speed());
    })();
  }
  function moshAll(host, wait) {
    [].forEach.call(host.querySelectorAll(".hs-markbox"), function (b) {
      mosh(b, wait);
    });
  }
  function unmoshAll(host) {
    [].forEach.call(host.querySelectorAll(".hs-markbox"), function (b) {
      unmosh(b);
    });
  }
  /* Hangs a mark in a layer of its own that no slide touches. holder is an empty
   box in the layout that says where; the mark shows only if it fits there. */
  function fixture(panel, holder, b) {
    b.classList.add("hs-fixture");
    panel.append(b);
    holder.style.width = b._m.w + "px";
    holder.style.height = b._m.h + "px";
    holder.style.flex = "none";
    function place() {
      var x = 0,
        y = 0,
        e = holder;
      if (!holder.isConnected || !holder.offsetWidth) return;
      while (e && e !== panel) {
        x += e.offsetLeft;
        y += e.offsetTop;
        e = e.offsetParent;
      }
      b.style.left = x + "px";
      b.style.top = y + "px";
      b.style.display = holder.parentElement.clientHeight >= b._m.h ? "" : "none";
    }
    if (window.ResizeObserver) {
      var ro = new ResizeObserver(place);
      ro.observe(panel);
      ro.observe(holder.parentElement);
    }
    b.place = place;
    requestAnimationFrame(place);
    return b;
  }
  /* menu entries in lettering; the selected one turns white inside an accent outline */
  function menu(host, items, o) {
    o = o || {};
    var i = 0;
    host.classList.add("hs-list");
    host.setAttribute("role", "listbox");
    host.tabIndex = -1;
    function sel(n) {
      i = n;
      [].forEach.call(host.children, function (b, k) {
        b.setAttribute("aria-selected", k === i);
        b.firstChild.classList.toggle("hs-sel", k === i);
      });
    }
    function fill(list) {
      host.innerHTML = "";
      list.forEach(function (it, k) {
        var b = el(
          "button",
          "",
          '<span class="hs-menu">' +
            esc(it.name) +
            '</span><span class="hs-small hs-2">' +
            esc(it.sub || "") +
            "</span>",
        );
        b.setAttribute("role", "option");
        b.tabIndex = -1;
        b.addEventListener("pointerenter", function () {
          sel(k);
        });
        b.addEventListener("click", function () {
          o.onPick && o.onPick(it);
        });
        host.append(b);
      });
      items = list;
      sel(0);
    }
    function key(e) {
      var n = items.length;
      if (!n) return;
      if (e.key === "ArrowDown" || (e.ctrlKey && e.key === "j")) sel((i + 1) % n);
      else if (e.key === "ArrowUp" || (e.ctrlKey && e.key === "k")) sel((i + n - 1) % n);
      else if (e.key === "Enter") o.onPick && o.onPick(items[i]);
      else return;
      e.preventDefault();
    }
    host.addEventListener("keydown", key);
    fill(items);
    return { fill: fill, key: key };
  }
