  /* ── dots ──────────────────────────────────────────────────────────────
   rows of characters: . empty   o dot   \ dot joined down-right   / dot joined down-left */
  function dotPath(rows, p, r) {
    /* a join always ends in a dot */
    rows = rows.map(function (x) {
      return x.split("");
    });
    rows.forEach(function (row, j) {
      row.forEach(function (ch, i) {
        if (ch !== "\\" && ch !== "/") return;
        var n = rows[j + 1],
          k = i + (ch === "/" ? -1 : 1);
        if (!n || k < 0) row[i] = "o";
        else if (!n[k] || n[k] === "." || n[k] === " ") n[k] = "o";
      });
    });
    var d = "",
      e = "",
      n = r * 0.38,
      R = p - r - n,
      c = p - r;
    rows.forEach(function (row, j) {
      row.forEach(function (ch, i) {
        if (ch === "." || ch === " ") return;
        var x = i * p + r,
          y = j * p + r;
        d +=
          "M" +
          (x - r) +
          " " +
          y +
          "a" +
          r +
          " " +
          r +
          " 0 1 0 " +
          2 * r +
          " 0a" +
          r +
          " " +
          r +
          " 0 1 0 " +
          -2 * r +
          " 0Z";
        if (ch !== "\\" && ch !== "/") return;
        var s = ch === "/" ? -1 : 1,
          f = s > 0 ? 0 : 1,
          X = function (v) {
            return x + s * v;
          };
        e +=
          "M" +
          X(0) +
          " " +
          y +
          "L" +
          X(r) +
          " " +
          y +
          "L" +
          X(r) +
          " " +
          (y + n) +
          "A" +
          R +
          " " +
          R +
          " 0 0 " +
          f +
          " " +
          X(p - n) +
          " " +
          (y + c) +
          "L" +
          X(p) +
          " " +
          (y + c) +
          "L" +
          X(p) +
          " " +
          (y + p) +
          "L" +
          X(c) +
          " " +
          (y + p) +
          "L" +
          X(c) +
          " " +
          (y + p - n) +
          "A" +
          R +
          " " +
          R +
          " 0 0 " +
          f +
          " " +
          X(n) +
          " " +
          (y + r) +
          "L" +
          X(0) +
          " " +
          (y + r) +
          "Z";
      });
    });
    return '<path d="' + d + '"/><path d="' + e + '"/>';
  }
  function dots(host, rows, o) {
    o = o || {};
    var p = o.pitch || 28,
      r = o.r || p * 0.41,
      w =
        Math.max.apply(
          null,
          rows.map(function (x) {
            return x.length;
          }),
        ) * p,
      h = rows.length * p;
    host.innerHTML =
      '<svg class="hs-dots" aria-hidden="true" width="' +
      w +
      '" height="' +
      h +
      '" viewBox="0 0 ' +
      w +
      " " +
      h +
      '"' +
      (o.color ? ' style="fill:var(--' + o.color + ')"' : "") +
      ">" +
      dotPath(rows, p, r) +
      "</svg>";
    return host;
  }
  var DIG = {
    0: ".ooooo.|oo...oo|oo.o.oo|oo.o.oo|oo...oo|.ooooo.",
    1: "..oo...|.ooo...|..oo...|..oo...|..oo...|ooooooo",
    2: "oooooo.|.....oo|.oooooo|oo.....|oo.....|ooooooo",
    3: "oooooo.|.....oo|..oooo.|.....oo|.....oo|oooooo.",
    4: "oo...oo|oo...oo|ooooooo|.....oo|.....oo|.....oo",
    5: "ooooooo|oo.....|oooooo.|.....oo|.....oo|oooooo.",
    6: ".ooooo.|oo.....|oooooo.|oo...oo|oo...oo|.ooooo.",
    7: "ooooooo|.....oo|....oo.|...oo..|...oo..|...oo..",
    8: ".ooooo.|oo...oo|.ooooo.|oo...oo|oo...oo|.ooooo.",
    9: ".ooooo.|oo...oo|.oooooo|.....oo|.....oo|.ooooo.",
    ":": ".|o|.|.|o|.",
  };
  function digits(host, text, o) {
    var rows = ["", "", "", "", "", ""];
    String(text)
      .split("")
      .forEach(function (c, i) {
        (DIG[c] || ".|.|.|.|.|.").split("|").forEach(function (r, j) {
          rows[j] += (i ? "." : "") + r;
        });
      });
    if (host._t !== text) {
      host._t = text;
      dots(host, rows, Object.assign({ pitch: 8 }, o));
    }
    return host;
  }

  /* ── vitals ── */
  function levelOf(mode, v) {
    if (mode === "battery") return v > 0.3 ? (v > 0.6 ? "good" : "fair") : v > 0.15 ? "heavy" : "critical";
    return v < 0.4 ? "calm" : v < 0.7 ? "busy" : v < 0.9 ? "heavy" : "critical";
  }
  function beat(ph) {
    var g = function (c, s) {
      var d = (ph - c) / s;
      return Math.exp((-d * d) / 2);
    };
    return (
      0.16 * g(0.2, 0.035) -
      0.16 * g(0.345, 0.014) +
      g(0.4, 0.017) -
      0.34 * g(0.45, 0.017) +
      0.26 * g(0.64, 0.05)
    );
  }
  var TR = [],
    trT = 0;
  function trTick() {
    trT = 0;
    TR = TR.filter(function (t) {
      return t.cv.isConnected;
    });
    if (!TR.length || document.hidden || SW.hold) return;
    TR.forEach(function (t) {
      t.draw();
    });
    if (!RM.matches) trT = setTimeout(trTick, 66);
  }
  document.addEventListener("visibilitychange", function () {
    if (!trT) trTick();
  });
  RM.addEventListener &&
    RM.addEventListener("change", function () {
      if (!trT) trTick();
    });
  /* heartbeat on a dot matrix. The pen writes left to right; older dots shrink. */
  function trace(cv, o) {
    o = Object.assign({ cols: 20, rows: 7, pitch: 4, mode: "load", value: 0.3 }, o);
    var W = o.cols * o.pitch,
      H = o.rows * o.pitch,
      cx = cv.getContext("2d"),
      hist = [],
      pos = 0,
      ph = 0,
      D = 0;
    cv.style.width = W + "px";
    cv.style.height = H + "px";
    cv.setAttribute("aria-hidden", "true");
    var val = function () {
      return typeof o.value === "function" ? o.value() : o.value;
    };
    function step(k) {
      var v = val(),
        bat = o.mode === "battery",
        stress = bat ? 1 - v : v,
        per = bat ? 17 - 5 * stress : 20 - 13 * stress,
        amp = bat ? 0.45 + 0.55 * v : 0.5 + 0.5 * v,
        lo = 9,
        hi = -9,
        i;
      for (i = 0; i < 24; i++) {
        ph += 1 / per / 24;
        if (ph > 1) ph -= 1;
        var y = beat(ph) * amp;
        lo = Math.min(lo, y);
        hi = Math.max(hi, y);
      }
      var R = o.rows - 1,
        base = Math.round(R * 0.7),
        row = function (y) {
          return clamp(Math.round(base - y * base * 1.02), 0, R);
        };
      hist[pos % o.cols] = [row(hi), row(lo), pos];
      pos++;
    }
    function draw() {
      if (!cv.offsetWidth) return;
      var d = Math.min(3, (devicePixelRatio || 1) * 1.5);
      if (D !== d) {
        D = d;
        cv.width = W * d;
        cv.height = H * d;
      }
      if (RM.matches && pos === 0) for (var i = 0; i < o.cols; i++) step();
      else if (!RM.matches) step();
      var cs = getComputedStyle(cv),
        lit = cs.getPropertyValue("--trace").trim() || token("accent"),
        un = cs.getPropertyValue("--unlit").trim() || token("slit"),
        p = o.pitch,
        r = p * 0.42;
      cx.setTransform(d, 0, 0, d, 0, 0);
      cx.clearRect(0, 0, W, H);
      for (var x = 0; x < o.cols; x++) {
        var h = hist[x],
          age = h ? (pos - 1 - h[2]) / o.cols : 1,
          a = h && h[0] <= h[1] ? h : null;
        for (var y = 0; y < o.rows; y++) {
          var on = a && y >= a[0] && y <= a[1],
            rr = on ? r * (age < 0.55 || RM.matches ? 1 : 1 - (age - 0.55) * 1.1) : r * 0.42;
          cx.fillStyle = on ? lit : un;
          cx.beginPath();
          cx.arc(x * p + p / 2, y * p + p / 2, rr, 0, 7);
          cx.fill();
        }
      }
    }
    for (var i = 0; i < o.cols - 3; i++) step();
    TR.push({ cv: cv, draw: draw });
    if (!trT) trT = setTimeout(trTick, 0);
    return { draw: draw };
  }
  function demoVitals() {
    var V = {
        cpu: 0.34,
        gpu: 0.28,
        batt: 0.36,
        ct: 58,
        gt: 52,
        thr: 5,
        ghz: 3.6,
        vram: 3.4,
        watt: 41,
        mem: 11.8,
        swap: 0.2,
        left: "1 h 15 min",
        draw: 18,
        top: "zen",
        topPct: 14,
      },
      t = 0;
    setInterval(function () {
      t++;
      var burst = t % 40 > 27 ? 0.42 : 0;
      V.cpu = clamp(V.cpu + (0.3 + burst + 0.08 * Math.sin(t * 0.7) - V.cpu) * 0.35, 0.03, 0.99);
      V.gpu = clamp(V.gpu + (0.26 + burst * 0.5 + 0.06 * Math.sin(t * 0.4 + 1) - V.gpu) * 0.3, 0.02, 0.99);
      V.batt = Math.max(0.05, V.batt - 0.00008);
      V.ct = 44 + 42 * V.cpu;
      V.gt = 40 + 40 * V.gpu;
      V.thr = Math.max(1, Math.round(16 * V.cpu));
      V.ghz = 2.4 + 2.6 * V.cpu;
      V.watt = 18 + 90 * V.gpu;
    }, 1000);
    return V;
  }
