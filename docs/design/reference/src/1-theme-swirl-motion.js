/* @ds-bundle: {"format":4,"namespace":"HyprSlate","components":[{"name":"Desktop"},{"name":"Bar"},{"name":"Run"},{"name":"GameMenu"},{"name":"System"},{"name":"ControlPanel"},{"name":"ColorPanel"},{"name":"Notifications"},{"name":"AskPanel"},{"name":"Swirl"},{"name":"Vitals"},{"name":"Workspaces"},{"name":"Options"},{"name":"MenuList"},{"name":"Dots"},{"name":"Marks"},{"name":"Lock"},{"name":"Shapes"},{"name":"BarPopups"},{"name":"Levels"},{"name":"Corners"},{"name":"Battery"},{"name":"WallpaperMenu"},{"name":"AppColors"},{"name":"Agenda"},{"name":"Permission"},{"name":"Keyboard"},{"name":"QuitMenu"}]} */
(function () {
  "use strict";
  var RM = matchMedia("(prefers-reduced-motion: reduce)"),
    ROOT = document.documentElement;
  function el(tag, cls, html) {
    var e = document.createElement(tag);
    if (tag === "button") e.type = "button";
    if (cls) e.className = cls;
    if (html != null) e.innerHTML = html;
    return e;
  }
  function esc(s) {
    return String(s).replace(/[&<>"]/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c];
    });
  }
  function token(n, f) {
    return (
      getComputedStyle(ROOT)
        .getPropertyValue("--" + n)
        .trim() || f
    );
  }
  function clamp(v, a, b) {
    return Math.max(a, Math.min(b, v));
  }
  var pct = function (v) {
    return Math.round(v * 100) + "%";
  };

  /* ── color math ── */
  function rgb(s) {
    s = s.replace("#", "");
    if (s.length === 3) s = s.replace(/./g, "$&$&");
    return [0, 2, 4].map(function (i) {
      return parseInt(s.substr(i, 2), 16) / 255;
    });
  }
  function toHex(a) {
    return (
      "#" +
      a
        .map(function (v) {
          return ("0" + Math.round(clamp(v, 0, 1) * 255).toString(16)).slice(-2);
        })
        .join("")
        .toUpperCase()
    );
  }
  function hsl(h) {
    var c = rgb(h),
      x = Math.max.apply(0, c),
      n = Math.min.apply(0, c),
      d = x - n,
      l = (x + n) / 2,
      H = 0;
    if (d)
      H =
        x === c[0] ? ((c[1] - c[2]) / d + 6) % 6 : x === c[1] ? (c[2] - c[0]) / d + 2 : (c[0] - c[1]) / d + 4;
    return [H * 60, d ? d / (1 - Math.abs(2 * l - 1)) : 0, l];
  }
  function fromHsl(h, s, l) {
    h = ((h % 360) + 360) % 360;
    var a = s * Math.min(l, 1 - l),
      f = function (n) {
        var k = (n + h / 30) % 12;
        return l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
      };
    return toHex([f(0), f(8), f(4)]);
  }
  function lum(h) {
    var c = rgb(h).map(function (v) {
      return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  }
  function contrast(a, b) {
    var x = lum(a),
      y = lum(b);
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  }
  function mix(a, b, t) {
    var x = rgb(a),
      y = rgb(b);
    return toHex(
      x.map(function (v, i) {
        return v + (y[i] - v) * t;
      }),
    );
  }
  /* moves lightness, never hue, until c reads on every ground */
  function readable(c, grounds, ratio) {
    var h = hsl(c),
      up = lum(grounds[0]) < 0.2,
      l = h[2],
      out = c,
      i = 0;
    var ok = function (x) {
      return grounds.every(function (g) {
        return contrast(x, g) >= ratio;
      });
    };
    while (!ok(out) && i++ < 100) {
      l = clamp(l + (up ? 0.01 : -0.01), 0, 1);
      out = fromHsl(h[0], h[1], l);
    }
    return out;
  }
  function onColor(c) {
    return contrast("#FFFFFF", c) >= 4.5 ? "#FFFFFF" : "#15101A";
  }

  /* ── theme: day or night, plus the user's own swirl, text and accent ── */
  var DEF = { swirl: ["#6F1FD0", "#12B5CE", "#FFD91F", "#ECE8CB"], ink: null, accent: null };
  var TH = { mode: "day", swirl: null, ink: null, accent: null },
    subs = [],
    KEY = "hyprslate.colors";
  function set(n, v) {
    if (v) ROOT.style.setProperty("--" + n, v);
    else ROOT.style.removeProperty("--" + n);
  }
  function applyTheme(quiet) {
    ROOT.dataset.theme = TH.mode;
    [
      "ink",
      "ink-2",
      "accent",
      "accent-fill",
      "on-accent",
      "on-swirl-2",
      "on-swirl-3",
      "swirl-1",
      "swirl-2",
      "swirl-3",
      "swirl-4",
    ].forEach(function (n) {
      set(n, null);
    });
    var g = [token("plate", "#ECE8CB"), token("ground", "#DFDEC0")];
    if (TH.swirl) {
      TH.swirl.forEach(function (c, i) {
        set("swirl-" + (i + 1), c);
      });
      set("on-swirl-2", onColor(TH.swirl[1]));
      set("on-swirl-3", onColor(TH.swirl[2]));
    }
    if (TH.ink) {
      var i = readable(TH.ink, g, 7);
      set("ink", i);
      set("ink-2", readable(mix(i, g[0], 0.36), g, 4.6));
    }
    if (TH.accent) {
      set("accent", readable(TH.accent, g, 4.6));
      set("accent-fill", TH.accent);
      set("on-accent", onColor(TH.accent));
    }
    if (!quiet)
      try {
        localStorage.setItem(KEY, JSON.stringify(TH));
      } catch (e) {}
    subs = subs.filter(function (f) {
      return f(theme) !== false;
    });
  }
  var theme = {
    get mode() {
      return TH.mode;
    },
    setMode: function (m) {
      TH.mode = m === "night" ? "night" : "day";
      applyTheme();
    },
    /* what the user picked, or the default of the current mode */
    get: function (k) {
      return k === "swirl"
        ? (TH.swirl || DEF.swirl).slice()
        : TH[k] || token(k === "accent" ? "accent-fill" : "ink").toUpperCase();
    },
    set: function (k, v) {
      TH[k] = v;
      applyTheme();
    },
    custom: function (k) {
      return !!TH[k];
    },
    revert: function (k) {
      (k ? [k] : ["swirl", "ink", "accent"]).forEach(function (n) {
        TH[n] = null;
      });
      applyTheme();
    },
    on: function (f) {
      subs.push(f);
    },
    load: function () {
      try {
        var o = JSON.parse(localStorage.getItem(KEY));
        if (o)
          ["mode", "swirl", "ink", "accent"].forEach(function (k) {
            if (o[k]) TH[k] = o[k];
          });
      } catch (e) {}
      applyTheme(true);
    },
    toml: function () {
      return (
        '[colors]\nmode = "' +
        TH.mode +
        '"\n' +
        (TH.swirl ? "swirl = " + JSON.stringify(TH.swirl) + "\n" : "") +
        (TH.ink ? 'text = "' + TH.ink + '"\n' : "") +
        (TH.accent ? 'accent = "' + TH.accent + '"\n' : "")
      );
    },
  };
  if (window.MutationObserver)
    new MutationObserver(function () {
      var t = ROOT.dataset.theme;
      if (t && t !== TH.mode && (t === "day" || t === "night")) {
        TH.mode = t;
        applyTheme(true);
      }
    }).observe(ROOT, { attributes: true, attributeFilter: ["data-theme"] });

  /* ── swirl ─────────────────────────────────────────────────────────────
   Polar twist around an eye, five rounds of sine feedback on the
   coordinates, then distance bands in four hard inks.
   panel   each panel has its own eye and its own moment. Full detail.
   screen  one eye for the whole screen. The field is computed at half
           the resolution, 12 times a second, and only the ink edges are drawn
           at full resolution.
   still   panel, frozen on one frame. */
  var FIELD_GLSL =
    "uniform vec2 uOrigin,uEye,uDpr; uniform float uTime,uUnit,uDiag,uH; uniform vec4 uP;\n" +
    "float field(){ vec2 d=uOrigin+vec2(gl_FragCoord.x,uH-gl_FragCoord.y)/uDpr-uEye; float r=length(d); float a=atan(d.y,d.x)+uP.w-uP.z*r/uDiag;\n" +
    " vec2 p=r/uUnit*vec2(cos(a),sin(a)),h=p,q=vec2(p.x+p.y); float t=uTime*2.;\n" +
    " for(int i=0;i<5;i++){ q+=sin(max(p.x,p.y))+p; p+=.5*vec2(cos(5.1+.353*q.y+.131*t),sin(q.x-.113*t)); p-=cos(p.x+p.y)-sin(.711*p.x-p.y); }\n" +
    " return length(p-h*.82)*.05*uP.x; }\n";
  var INK_GLSL =
    "uniform vec3 uInk[4]; uniform float uBand;\n" +
    "vec4 ink(float v){ float w=clamp(fwidth(v)*.75,1e-4,.4),b=uBand; vec3 c=uInk[0]; c=mix(c,uInk[1],smoothstep(b-w,b+w,v)); c=mix(c,uInk[2],smoothstep(b*2.-w,b*2.+w,v)); c=mix(c,uInk[3],smoothstep(b*2.9-w,b*2.9+w,v)); return vec4(c,1.); }\n";
  var HEAD = "#version 300 es\nprecision highp float;\n",
    VS =
      "#version 300 es\nvoid main(){vec2 p=vec2(gl_VertexID&1,gl_VertexID>>1)*4.-1.;gl_Position=vec4(p,0.,1.);}";
  var SW = { list: [], gl: null, raf: 0, last: 0, failed: false, mode: "panel", count: 0 };
  var FPS = { panel: 24, screen: 12, still: 0 },
    LITE = 2;
  function prog(gl, fs) {
    var p = gl.createProgram();
    [
      [gl.VERTEX_SHADER, VS],
      [gl.FRAGMENT_SHADER, HEAD + fs],
    ].forEach(function (s) {
      var x = gl.createShader(s[0]);
      gl.shaderSource(x, s[1]);
      gl.compileShader(x);
      gl.attachShader(p, x);
    });
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) return null;
    var u = {},
      n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
    for (var i = 0; i < n; i++) {
      var a = gl.getActiveUniform(p, i).name.replace("[0]", "");
      u[a] = gl.getUniformLocation(p, a);
    }
    return { p: p, u: u };
  }
  function swInit() {
    if (SW.gl || SW.failed) return;
    var c = document.createElement("canvas"),
      gl = c.getContext("webgl2", { antialias: false, alpha: false, preserveDrawingBuffer: true });
    if (!gl) {
      SW.failed = true;
      return;
    }
    SW.full = prog(gl, FIELD_GLSL + INK_GLSL + "out vec4 o; void main(){ o=ink(field()); }");
    if (!SW.full) {
      SW.failed = true;
      return;
    }
    if (gl.getExtension("EXT_color_buffer_float") || gl.getExtension("EXT_color_buffer_half_float")) {
      SW.fld = prog(gl, FIELD_GLSL + "out vec4 o; void main(){ o=vec4(field(),0.,0.,1.); }");
      SW.ink = prog(
        gl,
        INK_GLSL +
          "uniform sampler2D uF; uniform vec2 uK; out vec4 o; void main(){ o=ink(texture(uF,gl_FragCoord.xy*uK).r); }",
      );
      SW.tex = gl.createTexture();
      SW.fb = gl.createFramebuffer();
      SW.tw = SW.th = 0;
    }
    SW.c = c;
    SW.gl = gl;
  }
  function swTex(w, h) {
    var gl = SW.gl;
    if (w <= SW.tw && h <= SW.th) return true;
    SW.tw = Math.max(w, SW.tw);
    SW.th = Math.max(h, SW.th);
    gl.bindTexture(gl.TEXTURE_2D, SW.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16F, SW.tw, SW.th, 0, gl.RED, gl.HALF_FLOAT, null);
    [
      [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
      [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
      [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
      [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
    ].forEach(function (x) {
      gl.texParameteri(gl.TEXTURE_2D, x[0], x[1]);
    });
    gl.bindFramebuffer(gl.FRAMEBUFFER, SW.fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, SW.tex, 0);
    var ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    if (!ok) SW.fld = null;
    return ok;
  }
  function inks(s) {
    var n = TH.mode === "night" ? 0.8 : 1;
    return [].concat.apply(
      [],
      (s.o.inks || ["swirl-1", "swirl-2", "swirl-3", "swirl-4"]).map(function (i) {
        return rgb(i[0] === "#" ? i : token(i, "#6F1FD0")).map(function (v) {
          return v * n;
        });
      }),
    );
  }
  function swPaint(s, t) {
    var cv = s.cv,
      w = cv.offsetWidth,
      h = cv.offsetHeight;
    if (!w || !h) return;
    var gl = SW.gl,
      o = s.o,
      mode = SW.mode,
      shared = mode === "screen";
    var d = Math.min(2, devicePixelRatio || 1),
      W = Math.max(1, Math.round(w * d)),
      H = Math.max(1, Math.round(h * d));
    if (cv.width !== W) cv.width = W;
    if (cv.height !== H) cv.height = H;
    if (SW.c.width < W) SW.c.width = W;
    if (SW.c.height < H) SW.c.height = H;
    var scr = o.screen,
      host = (shared && scr) || o.panel || cv,
      r = cv.getBoundingClientRect(),
      R = host.getBoundingClientRect(),
      k = r.width / w || 1,
      hw = host.offsetWidth,
      hh = host.offsetHeight,
      diag = scr ? Math.hypot(scr.offsetWidth, scr.offsetHeight) : 2200,
      eye = shared && scr ? [0.5, 0.5] : o.eye;
    if (!s.ink || s.tick !== SW.tick) {
      s.ink = inks(s);
      s.tick = SW.tick;
    }
    function field(P, W2, H2) {
      var u = P.u;
      gl.useProgram(P.p);
      gl.viewport(0, 0, W2, H2);
      gl.uniform2f(u.uOrigin, (r.left - R.left) / k, (r.top - R.top) / k);
      gl.uniform2f(u.uEye, hw * eye[0], hh * eye[1]);
      gl.uniform2f(u.uDpr, W2 / w, H2 / h);
      gl.uniform1f(u.uTime, mode === "still" ? o.seed : shared ? t * o.speed + 31 : (s.ph || 0) + o.seed);
      gl.uniform1f(u.uUnit, diag / o.scale);
      gl.uniform1f(u.uDiag, diag);
      gl.uniform1f(u.uH, H2);
      gl.uniform4f(u.uP, o.contrast, 0, o.twist, o.turn);
      SW.count += W2 * H2;
    }
    function ink(P) {
      gl.uniform3fv(P.u.uInk, s.ink);
      gl.uniform1f(P.u.uBand, o.band);
    }
    var lw = Math.ceil(W / LITE) + 1,
      lh = Math.ceil(H / LITE) + 1;
    if (shared && SW.fld && swTex(lw, lh)) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, SW.fb);
      field(SW.fld, lw, lh);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.useProgram(SW.ink.p);
      gl.bindTexture(gl.TEXTURE_2D, SW.tex);
      gl.viewport(0, 0, W, H);
      ink(SW.ink);
      gl.uniform2f(SW.ink.u.uK, lw / W / SW.tw, lh / H / SW.th);
    } else {
      field(SW.full, W, H);
      ink(SW.full);
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    s.cx.drawImage(SW.c, 0, SW.c.height - H, W, H, 0, 0, W, H);
  }
  function swLoop(now) {
    SW.raf = 0;
    var live = SW.list.filter(function (s) {
      return s.seen && !s.paused && s.cv.isConnected && (!SW.hold || SW.hold.contains(s.cv));
    });
    if (!live.length || document.hidden) return;
    var fps = FPS[SW.mode];
    if (!fps || now - SW.last >= 1000 / fps - 2) {
      var dt = Math.min(0.1, (now - (SW.seen || now)) / 1000);
      SW.last = SW.seen = now;
      live.forEach(function (s) {
        s.ph = (s.ph || 0) + dt * s.o.speed * (1 + (s.boost || 0));
        s.boost = (s.boost || 0) * Math.exp(-dt * 2.6);
        swPaint(s, now / 1000);
      });
    }
    if (!RM.matches && fps) SW.raf = requestAnimationFrame(swLoop);
  }
  function swKick() {
    if (!SW.raf && SW.gl) {
      SW.last = 0;
      SW.raf = requestAnimationFrame(swLoop);
    }
  }
  document.addEventListener("visibilitychange", swKick);
  RM.addEventListener && RM.addEventListener("change", swKick);
  theme.on(function () {
    SW.tick = (SW.tick || 0) + 1;
    swKick();
  });
  var modeSubs = [];
  function swirlMode(m) {
    if (m) {
      SW.mode = m;
      swKick();
      modeSubs.forEach(function (f) {
        f(m);
      });
    }
    return SW.mode;
  }
  function swirl(cv, opts) {
    swInit();
    cv.classList.add("hs-swirl");
    var o = Object.assign(
        {
          screen: null,
          panel: null,
          eye: [0.5, 0.5],
          speed: 0.32,
          seed: 31,
          scale: 30,
          contrast: 3.3,
          band: 0.42,
          twist: 6,
          turn: 302.2,
          inks: null,
        },
        opts,
      ),
      s = { cv: cv, cx: cv.getContext("2d"), o: o, seen: true, paused: false };
    if (SW.failed) {
      cv.style.background = "var(--swirl-1)";
      return { surge: function () {}, pause: function () {}, stop: function () {}, set: function () {} };
    }
    SW.list.push(s);
    if (window.IntersectionObserver) {
      s.io = new IntersectionObserver(function (e) {
        s.seen = e[e.length - 1].isIntersecting;
        swKick();
      });
      s.io.observe(cv);
    }
    if (window.ResizeObserver) {
      s.ro = new ResizeObserver(function () {
        SW.last = 0;
        swKick();
      });
      s.ro.observe(cv);
    }
    swKick();
    return {
      surge: function (n) {
        s.boost = n || 9;
        swKick();
      },
      pause: function (p) {
        s.paused = p !== false;
        swKick();
      },
      set: function (k) {
        Object.assign(o, k);
        s.ink = null;
        swKick();
      },
      stop: function () {
        SW.list = SW.list.filter(function (x) {
          return x !== s;
        });
        s.io && s.io.disconnect();
        s.ro && s.ro.disconnect();
      },
    };
  }

  /* ── open and close, at two speeds ──────────────────────────────────────
   Controls: fast. They cascade top to bottom and answer from the first frame.
   Decoration (swirl, frame, title, marks): the game's own pace, never in the way. */
  var UNITS =
    ".hs-btn,.hs-dev,.hs-wk,.hs-gtab,.hs-row,.hs-tabs,.hs-wheel,.hs-inks,.hs-note,.hs-caption,.hs-menu-sm,.hs-in,.hs-x,.hs-unit,.hs-you,.hs-it,.hs-list > button,.hs-run-list > button";
  function cascade(host) {
    var u = [].filter.call(host.querySelectorAll(UNITS), function (e) {
        return !e.parentElement.closest(UNITS);
      }),
      gap = Math.min(16, 180 / Math.max(1, u.length));
    u.forEach(function (e, i) {
      e.classList.add("hs-u");
      e.style.setProperty("--d", (i * gap).toFixed(1) + "ms");
    });
  }
  function speed() {
    return parseFloat(getComputedStyle(ROOT).getPropertyValue("--k-all")) || 1;
  }
  /* Interrupting. An animation that is cut short must not jump to its end first.
   carry() notes how every moving part looks right now, lets swap() change the
   classes, then makes each new animation start from that look. Parts the new
   state does not animate are held (leaving) or eased back (arriving).
   Returns how long the new state takes, in ms. */
  var LOOK = ["opacity", "transform", "clipPath"];
  function finite(a) {
    var t =
      a.effect && a.effect.target && !a.effect.pseudoElement
        ? a.effect.getComputedTiming().endTime
        : Infinity;
    return isFinite(t) && !("transitionProperty" in a) && a.animationName !== "hs-drain";
  }
  function carry(e, swap, arriving) {
    if (!e.getAnimations) {
      swap();
      return 0;
    }
    var old = e.getAnimations({ subtree: true }).filter(finite),
      was = new Map();
    old.forEach(function (a) {
      var t = a.effect.target;
      if (was.has(t)) return;
      var c = getComputedStyle(t),
        v = {};
      LOOK.forEach(function (p) {
        v[p] = c[p];
      });
      was.set(t, v);
    });
    (e._held || []).forEach(function (a) {
      a.cancel();
    });
    e._held = [];
    swap();
    void e.offsetWidth;
    var now = e.getAnimations({ subtree: true }).filter(finite),
      done = new Map(),
      end = 0;
    now.forEach(function (a) {
      var t = a.effect.target,
        v = was.get(t),
        k = a.effect.getKeyframes(),
        d = done.get(t) || {};
      LOOK.forEach(function (p) {
        if (
          k.some(function (f) {
            return p in f;
          })
        )
          d[p] = 1;
      });
      done.set(t, d);
      end = Math.max(end, a.effect.getComputedTiming().endTime - (a.currentTime || 0));
      if (!v || old.indexOf(a) >= 0) return;
      var f = {},
        l = {},
        any = false;
      LOOK.forEach(function (p) {
        if (!d[p] || !(p in k[k.length - 1] || p in k[0])) return;
        any = true;
        f[p] = p === "clipPath" && v[p] === "none" ? "inset(0px)" : v[p];
        l[p] = p in k[k.length - 1] ? k[k.length - 1][p] : getComputedStyle(t)[p];
      });
      if (!any) return;
      f.easing = k[0].easing;
      a.effect.setKeyframes([f, l]);
    });
    was.forEach(function (v, t) {
      if (!t.isConnected) return;
      var d = done.get(t) || {},
        c = getComputedStyle(t);
      LOOK.forEach(function (p) {
        if (d[p] || c[p] === v[p]) return;
        var a = {},
          b = {};
        a[p] = v[p];
        b[p] = arriving ? (p === "clipPath" && c[p] === "none" ? "inset(0px)" : c[p]) : v[p];
        e._held.push(
          t.animate([a, b], {
            duration: arriving ? 110 * speed() : 6e4,
            fill: "both",
            easing: "cubic-bezier(.12, .8, .2, 1)",
          }),
        );
      });
    });
    return end;
  }
  function free(e) {
    (e._held || []).forEach(function (a) {
      a.cancel();
    });
    e._held = [];
  }
  function show(e, on, o) {
    if (on === (!e.hidden && !e._out)) return;
    clearTimeout(e._t);
    var k = speed();
    var T = carry(
      e,
      function () {
        e.style.setProperty("--k", k);
        e._out = !on;
        e.hidden = false;
        e.inert = !on;
        e.classList.remove("hs-open", "hs-close", "hs-swap");
        if (on) {
          cascade(e);
          moshAll(e, 260);
        } else unmoshAll(e);
        e.classList.add(on ? "hs-open" : "hs-close");
        if (o && o.swap) e.classList.add("hs-swap");
      },
      on,
    );
    if (!on && o && o.swap) T = Math.max(T, 700 * k);
    var end = function () {
      e.classList.remove("hs-open", "hs-close", "hs-swap");
      free(e);
      if (!on) e.hidden = true;
      e._out = false;
      o && o.done && o.done();
    };
    e._t = setTimeout(end, RM.matches ? 0 : T + 16);
    swKick();
  }
  var isOpen = function (e) {
    return !e.hidden && !e._out;
  };
