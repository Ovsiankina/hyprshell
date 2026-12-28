  /* ── system: everything btop shows ── */
  function demoSystem(V) {
    var R = Math.random,
      S = {
        V: V,
        thr: [],
        tt: [],
        load: [1.24, 0.98, 0.81],
        up: 273840,
        mem: { total: 31.2, used: 11.8, cached: 9.6, free: 9.8 },
        swap: { total: 8, used: 0.2 },
        cw: 62,
        gpu: { clk: 1890, mclk: 14001, vt: 12, enc: 0, dec: 6, rx: 210, tx: 64, fan: 34 },
        disks: [
          { m: "/", t: 931, u: 412, r: 0.4, w: 1.2, b: 2 },
          { m: "/home", t: 1863, u: 1240, r: 2.1, w: 0.8, b: 3 },
          { m: "/games", t: 1863, u: 1571, r: 0, w: 0, b: 0 },
          { m: "/boot", t: 1, u: 0.3, r: 0, w: 0, b: 0 },
        ],
        net: { dev: "enp5s0", ip: "192.168.1.24", d: 1.4, u: 0.3, dt: 18.4, ut: 2.1, dp: 48.2, up: 9.6 },
        subs: [],
      };
    var P = [
      [1, "systemd", "/sbin/init", 1, "root", 14, 0.1, 0],
      [812, "NetworkManager", "--no-daemon", 4, "root", 22, 0.1, 1],
      [840, "bluetoothd", "", 1, "root", 9, 0.1, 1],
      [1204, "pipewire", "", 3, "david", 38, 1.2, 1],
      [1207, "wireplumber", "", 6, "david", 31, 0.2, 1],
      [1320, "Hyprland", "", 9, "david", 286, 5.4, 1],
      [1402, "hyprshell", "", 14, "david", 311, 2.2, 1320],
      [1811, "kitty", "", 8, "david", 142, 1.1, 1320],
      [1816, "zsh", "", 1, "david", 9, 0.1, 1811],
      [2954, "cargo", "run -p hyprshell", 5, "david", 88, 1.8, 1816],
      [2971, "rustc", "--crate-name hyprshell", 17, "david", 1430, 16, 2954],
      [1840, "nvim", "bar.rs", 3, "david", 64, 0.6, 1811],
      [2210, "zen", "", 96, "david", 1890, 9.5, 1320],
      [2266, "zen: web content", "docs.rs", 28, "david", 742, 4.2, 2210],
      [2301, "zen: web content", "claude.ai", 31, "david", 903, 6.8, 2210],
      [3120, "steam", "", 42, "david", 512, 1.6, 1320],
      [3388, "Wwise.exe", "", 61, "david", 1204, 3.4, 1320],
      [3402, "wineserver", "", 1, "david", 24, 0.5, 1],
      [3551, "mpv", "recording.mp4", 12, "david", 188, 2.6, 1320],
      [3610, "hypridle", "", 1, "david", 7, 0, 1320],
    ];
    S.procs = P.map(function (p) {
      return {
        pid: p[0],
        name: p[1],
        cmd: p[2],
        th: p[3],
        user: p[4],
        mem: p[5],
        w: p[6],
        par: p[7],
        cpu: p[6],
        h: [],
        age: S.up - p[0] * 40,
        r: R() < 0.4 ? R() : 0,
        wr: R() < 0.4 ? R() * 0.8 : 0,
        nice: 0,
        st: p[6] > 1.5 ? "running" : "sleeping",
      };
    });
    function tick() {
      var i,
        sum = 0,
        near = function (v, t, k) {
          return v + (t - v) * k;
        };
      for (i = 0; i < 16; i++) {
        S.thr[i] = clamp(
          near(
            S.thr[i] == null ? V.cpu : S.thr[i],
            V.cpu * (0.45 + 1.1 * Math.abs(Math.sin(i * 2.3))) + (R() - 0.5) * 0.22,
            0.5,
          ),
          0.01,
          1,
        );
        S.tt[i] = Math.round(40 + S.thr[i] * 42 + (i % 3));
      }
      S.procs.forEach(function (p) {
        p.cpu = p.w * (0.6 + R() * 0.8);
        sum += p.cpu;
      });
      S.procs.forEach(function (p) {
        p.cpu = (p.cpu / sum) * V.cpu * 100;
        p.h.push(p.cpu);
        if (p.h.length > 8) p.h.shift();
        p.mem *= 1 + (R() - 0.5) * 0.004;
        if (p.r) p.r = R() * 1.4;
        if (p.wr) p.wr = R();
      });
      S.load[0] = near(S.load[0], V.cpu * 5, 0.06);
      S.load[1] = near(S.load[1], S.load[0], 0.02);
      S.load[2] = near(S.load[2], S.load[1], 0.008);
      S.up++;
      S.cw = Math.round(28 + V.cpu * 92);
      S.mem.used = clamp(S.mem.used + (R() - 0.5) * 0.08, 10, 14);
      S.mem.cached = clamp(S.mem.cached + (R() - 0.5) * 0.03, 9, 11);
      S.mem.free = S.mem.total - S.mem.used - S.mem.cached;
      V.mem = S.mem.used;
      var g = S.gpu;
      g.clk = Math.round(780 + V.gpu * 2100);
      g.enc = Math.round(clamp(g.enc + (R() - 0.5) * 3, 0, 9));
      g.dec = Math.round(clamp(g.dec + (R() - 0.5) * 5, 2, 18));
      g.rx = Math.round(60 + R() * 400 * V.gpu * 2);
      g.tx = Math.round(20 + R() * 90);
      g.fan = Math.round(28 + V.gpu * 40);
      S.disks.forEach(function (d, i) {
        if (i > 2) return;
        var b = R() < (i === 2 ? 0.12 : 0.4);
        d.r = b ? R() * [18, 60, 140][i] : near(d.r, 0, 0.7);
        d.w = b ? R() * [24, 30, 8][i] : near(d.w, 0, 0.7);
        d.b = Math.round(clamp((d.r + d.w) / 2.2, 0, 100));
      });
      var n = S.net;
      n.d = Math.max(0.02, near(n.d, R() < 0.15 ? R() * 40 : 1.2, 0.45));
      n.u = Math.max(0.01, near(n.u, R() < 0.1 ? R() * 8 : 0.3, 0.45));
      n.dp = Math.max(n.dp, n.d);
      n.up = Math.max(n.up, n.u);
      n.dt += n.d / 1024;
      n.ut += n.u / 1024;
      S.subs = S.subs.filter(function (f) {
        return f() !== false;
      });
    }
    tick();
    setInterval(tick, 1000);
    return S;
  }
  /* a minute of history as a dot matrix. up: grows upward, down: hangs from the top. Newest on the right. */
  function graph(cv, o) {
    var cols = o.cols,
      rows = o.rows,
      p = o.pitch || 8,
      W = cols * p,
      H = rows * p,
      cx = cv.getContext("2d"),
      h = [],
      t = 0;
    cv.style.width = W + "px";
    cv.style.height = H + "px";
    cv.width = W * 2;
    cv.height = H * 2;
    cv.setAttribute("aria-hidden", "true");
    var w = o.value(),
      hit = 0;
    while (h.length < cols) {
      if (Math.random() < 0.07) hit = 0.15 + Math.random() * 0.4;
      hit *= 0.72;
      w += (o.value() - w) * 0.2 + (Math.random() - 0.5) * 0.07;
      h.push(clamp(w + hit, 0.01, 1));
    }
    function draw() {
      var a = token(o.ink || "accent"),
        un = token("slit"),
        red = token("red");
      cx.setTransform(2, 0, 0, 2, 0, 0);
      cx.clearRect(0, 0, W, H);
      h.forEach(function (v, i) {
        var n = v > 0.004 ? Math.max(1, Math.round(v * rows)) : 0;
        for (var j = 0; j < rows; j++) {
          var on = j < n;
          cx.fillStyle = on ? (o.hot && v >= 0.9 ? red : a) : un;
          cx.beginPath();
          cx.arc(i * p + p / 2, (o.down ? j + 0.5 : rows - j - 0.5) * p, on ? p * 0.41 : p * 0.15, 0, 7);
          cx.fill();
        }
      });
    }
    draw();
    theme.on(function () {
      if (!cv.isConnected && t++) return false;
      draw();
    });
    return function (v) {
      h.push(clamp(v, 0, 1));
      h.shift();
      if (cv.offsetWidth) draw();
    };
  }
  function meter(n) {
    var s = "";
    for (var i = 0; i < n; i++) s += "<i></i>";
    return '<span class="hs-meter">' + s + "</span>";
  }
  function lit(m, v) {
    var c = m.children,
      n = v > 0.005 ? Math.max(1, Math.round(v * c.length)) : 0;
    for (var i = 0; i < c.length; i++) c[i].className = i < n ? "on" : "";
    m.toggleAttribute("data-hot", v >= 0.9);
  }
  function dur(s) {
    var d = Math.floor(s / 86400),
      h = Math.floor((s % 86400) / 3600),
      m = Math.floor((s % 3600) / 60);
    return d ? d + " d " + h + " h" : h ? h + " h " + m + " min" : m + " min";
  }
  var mb = function (v) {
      return v >= 1000 ? (v / 1024).toFixed(1) + " GB" : Math.round(v) + " MB";
    },
    rate = function (v) {
      return v >= 1 ? v.toFixed(1) + " MB/s" : v < 0.001 ? "0" : Math.round(v * 1024) + " KB/s";
    },
    gb = function (v) {
      return v >= 1000
        ? (v / 1024).toFixed(1) + " TB"
        : v < 10
          ? v.toFixed(1) + " GB"
          : Math.round(v) + " GB";
    };
  function systemPanel(host, o) {
    o = o || {};
    var S = o.system || demoSystem(o.vitals || demoVitals()),
      V = S.V;
    host.classList.add("hs-sys");
    function sec(cls, title) {
      var s = el(
        "section",
        "hs-unit hs-sec " + cls,
        '<header><b class="hs-head">' +
          title +
          '</b><span class="hs-small hs-2"></span><span class="hs-small end"></span></header>',
      );
      s.sub = s.querySelector("header .hs-2");
      s.end = s.querySelector(".end");
      s.setAttribute("aria-label", title);
      host.append(s);
      return s;
    }
    function cv(p) {
      var c = el("canvas");
      p.append(c);
      return c;
    }
    function kv(p, n) {
      var d = el("dl", "hs-kv hs-small");
      p.append(d);
      return function (rows) {
        d.innerHTML = rows
          .map(function (r) {
            return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>";
          })
          .join("");
      };
    }
    var C = sec("cpu", "cpu"),
      cg = graph(cv(C), {
        cols: 76,
        rows: 14,
        value: function () {
          return V.cpu;
        },
        hot: 1,
      }),
      T = el("div", "hs-threads hs-small");
    C.append(T);
    var th = S.thr.map(function (x, i) {
      var d = el("div", "", "<span>" + i + "</span>" + meter(10) + "<b></b><span></span>");
      T.append(d);
      return d;
    });
    var G = sec("gpu", "gpu"),
      gg = graph(cv(G), {
        cols: 76,
        rows: 9,
        value: function () {
          return V.gpu;
        },
        hot: 1,
      }),
      gk = kv(G);
    var M = sec("mem", "memory"),
      mr = ["used", "available", "cached", "free", "swap"].map(function (n) {
        var d = el("div", "hs-bar-row hs-small", "<span>" + n + "</span><b></b>" + meter(30));
        M.append(d);
        return d;
      }),
      mg = graph(cv(M), {
        cols: 34,
        rows: 6,
        value: function () {
          return S.mem.used / S.mem.total;
        },
      });
    var D = sec("disks", "disks"),
      dr = S.disks.map(function (x) {
        var d = el(
          "div",
          "hs-bar-row hs-small",
          "<span>" + x.m + "</span><b></b>" + meter(30) + '<em class="hs-2"></em>',
        );
        D.append(d);
        return d;
      });
    var N = sec("net", "network"),
      ng = graph(cv(N), {
        cols: 48,
        rows: 7,
        value: function () {
          return Math.sqrt(S.net.d / 50);
        },
      }),
      nu = graph(cv(N), {
        cols: 48,
        rows: 5,
        value: function () {
          return Math.sqrt(S.net.u / 12);
        },
        down: 1,
        ink: "ink",
      }),
      nk = kv(N);
    /* processes */
    var P = sec("procs", "processes"),
      F = el("input", "hs-hex"),
      tools = el("span", "hs-tools hs-small"),
      sort = "cpu",
      rev = false,
      tree = false,
      per = false,
      pick = 2971,
      view = [],
      sure = 0;
    F.placeholder = "filter";
    F.setAttribute("aria-label", "filter processes");
    F.spellcheck = false;
    function sw(name, get, flip) {
      var b = el("button", "", LINK + name);
      b.p = function () {
        b.setAttribute("aria-pressed", get());
      };
      b.addEventListener("click", function () {
        flip();
        b.p();
        list();
      });
      b.p();
      tools.append(b);
      return b;
    }
    var bt = sw(
        "tree",
        function () {
          return tree;
        },
        function () {
          tree = !tree;
        },
      ),
      bc = sw(
        "per core",
        function () {
          return per;
        },
        function () {
          per = !per;
        },
      ),
      br = sw(
        "reverse",
        function () {
          return rev;
        },
        function () {
          rev = !rev;
        },
      );
    P.querySelector("header").append(tools, F);
    var COL = [
        ["pid", "pid"],
        ["name", "program"],
        ["th", "threads"],
        ["user", "user"],
        ["mem", "memory"],
        ["cpu", "cpu"],
      ],
      hd = el("div", "hs-proc hs-proc-h hs-small"),
      B = el("div", "hs-procs hs-small"),
      X = el("div", "hs-detail");
    B.tabIndex = 0;
    B.setAttribute("role", "listbox");
    B.setAttribute("aria-label", "processes");
    COL.forEach(function (c) {
      var b = el("button", "", c[1]);
      b.addEventListener("click", function () {
        if (sort === c[0]) {
          rev = !rev;
          br.p();
        }
        sort = c[0];
        list();
      });
      b.k = c[0];
      hd.append(b);
    });
    P.append(hd, B, X);
    var info = el("div", "hs-small"),
      acts = el("div"),
      end = el("button", "hs-menu-sm", "terminate"),
      kill = el("button", "hs-menu-sm", "kill"),
      sig = choice("signal", { options: ["SIGHUP", "SIGINT", "SIGSTOP", "SIGCONT", "SIGUSR1", "SIGUSR2"] }),
      nice = choice("nice", {
        options: ["0", "5", "10", "19", "-5", "-10"],
        onChange: function (v) {
          var p = cur();
          if (p) p.nice = +v;
        },
      });
    sig.classList.add("hs-small");
    nice.classList.add("hs-small");
    var send = el("button", "hs-menu-sm", "send");
    send.addEventListener("click", function () {
      var p = cur();
      if (!p) return;
      var v = sig.querySelector(".hs-val").textContent;
      if (v === "SIGSTOP") p.st = "stopped";
      if (v === "SIGCONT") p.st = "running";
      detail();
    });
    acts.append(end, kill, nice, sig, send);
    X.append(info, acts);
    function cur() {
      return S.procs.filter(function (p) {
        return p.pid === pick;
      })[0];
    }
    function drop(b, word) {
      return function () {
        var p = cur();
        if (!p) return;
        if (sure !== b) {
          sure = b;
          b.textContent = "sure?";
          b.classList.add("hs-sel");
          clearTimeout(b._t);
          b._t = setTimeout(calm, 2500);
          return;
        }
        calm();
        var i = view.indexOf(p);
        S.procs = S.procs.filter(function (x) {
          return x !== p;
        });
        S.procs.forEach(function (x) {
          if (x.par === p.pid) x.par = 1;
        });
        var nx = view[i + 1] || view[i - 1];
        pick = nx ? nx.pid : 0;
        list();
      };
    }
    function calm() {
      sure = 0;
      end.textContent = "terminate";
      kill.textContent = "kill";
      end.classList.remove("hs-sel");
      kill.classList.remove("hs-sel");
    }
    end.addEventListener("click", drop(end));
    kill.addEventListener("click", drop(kill));
    function order(a, b) {
      var x = a[sort],
        y = b[sort],
        r =
          typeof x === "string"
            ? x.toLowerCase().localeCompare(y.toLowerCase())
            : sort === "pid"
              ? x - y
              : y - x;
      return rev ? -r : r;
    }
    function list() {
      var q = F.value.toLowerCase().trim(),
        L = S.procs
          .filter(function (p) {
            return !q || (p.name + " " + p.cmd + " " + p.user + " " + p.pid).toLowerCase().indexOf(q) >= 0;
          })
          .sort(order);
      L.forEach(function (p) {
        p.d = 0;
      });
      if (tree && !q) {
        var out = [],
          go = function (par, d) {
            L.forEach(function (p) {
              if (p.par === par) {
                p.d = d;
                out.push(p);
                go(p.pid, d + 1);
              }
            });
          };
        go(0, 0);
        L = out;
      }
      view = L;
      [].forEach.call(hd.children, function (b) {
        b.setAttribute("aria-sort", b.k === sort ? (rev ? "ascending" : "descending") : "none");
      });
      while (B.children.length > L.length) B.lastChild.remove();
      while (B.children.length < L.length) {
        var r = el(
          "div",
          "hs-proc",
          "<span></span><span></span><span></span><span></span><span></span><span>" +
            meter(5) +
            "<b></b></span>",
        );
        r.setAttribute("role", "option");
        r.addEventListener("pointerdown", function () {
          choose(this.pid);
        });
        B.append(r);
      }
      L.forEach(function (p, i) {
        var r = B.children[i],
          c = r.children,
          v = per ? p.cpu * 16 : p.cpu;
        r.pid = p.pid;
        r.setAttribute("aria-selected", p.pid === pick);
        c[0].textContent = p.pid;
        c[1].innerHTML =
          '<span style="padding-left:' +
          p.d * 14 +
          'px">' +
          (p.d ? '<i class="hs-br"></i>' : "") +
          esc(p.name) +
          '</span> <span class="hs-2">' +
          esc(p.cmd) +
          "</span>";
        c[2].textContent = p.th;
        c[3].textContent = p.user;
        c[4].textContent = mb(p.mem);
        lit(c[5].firstChild, clamp(p.cpu / 12, 0, 1));
        c[5].firstChild.removeAttribute("data-hot");
        c[5].lastChild.textContent = v.toFixed(1);
      });
      detail();
      P.sub.textContent = L.length + " of " + S.procs.length;
    }
    function detail() {
      var p = cur();
      X.style.visibility = p ? "" : "hidden";
      if (!p) return;
      var par = S.procs.filter(function (x) {
        return x.pid === p.par;
      })[0];
      info.innerHTML =
        "<b>" +
        esc(p.name) +
        '</b> <span class="hs-2">' +
        esc(p.st) +
        " for " +
        dur(Math.max(60, S.up - p.age > 0 ? (p.pid % 4000) + 300 : 600)) +
        ", parent " +
        esc(par ? par.name : "none") +
        ", reads " +
        rate(p.r) +
        ", writes " +
        rate(p.wr) +
        "</span>";
      nice.set(String(p.nice));
    }
    function choose(id) {
      pick = id;
      calm();
      [].forEach.call(B.children, function (r) {
        var on = r.pid === id;
        r.setAttribute("aria-selected", on);
        if (on) {
          if (r.offsetTop < B.scrollTop) B.scrollTop = r.offsetTop;
          else if (r.offsetTop + r.offsetHeight > B.scrollTop + B.clientHeight)
            B.scrollTop = r.offsetTop + r.offsetHeight - B.clientHeight;
        }
      });
      detail();
    }
    F.addEventListener("input", list);
    F.addEventListener("keydown", function (e) {
      if (e.key === "Enter" || e.key === "ArrowDown") {
        e.preventDefault();
        if (view[0]) choose(view[0].pid);
        B.focus({ preventScroll: true });
      } else if (e.key === "Escape" && F.value) {
        e.stopPropagation();
        F.value = "";
        list();
      }
    });
    B.addEventListener("keydown", function (e) {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      var i = view
          .map(function (p) {
            return p.pid;
          })
          .indexOf(pick),
        k = e.key,
        ks = COL.map(function (c) {
          return c[0];
        }),
        si = ks.indexOf(sort),
        go = function (n) {
          n = view[clamp(n, 0, view.length - 1)];
          n && choose(n.pid);
        };
      if (k === "ArrowDown" || k === "j") go(i + 1);
      else if (k === "ArrowUp" || k === "k") go(i - 1);
      else if (k === "g") go(0);
      else if (k === "G") go(1e4);
      else if (k === "ArrowRight" || k === "l") {
        sort = ks[(si + 1) % 6];
        list();
      } else if (k === "ArrowLeft" || k === "h") {
        sort = ks[(si + 5) % 6];
        list();
      } else if (k === "f" || k === "/") F.focus({ preventScroll: true });
      else if (k === "e") bt.click();
      else if (k === "c") bc.click();
      else if (k === "r") br.click();
      else if (k === "t") end.click();
      else if (k === "K") kill.click();
      else return;
      e.preventDefault();
      e.stopPropagation();
    });
    function upd() {
      if (!host.isConnected) return;
      cg(V.cpu);
      gg(V.gpu);
      ng(Math.sqrt(S.net.d / 50));
      nu(Math.sqrt(S.net.u / 12));
      mg(S.mem.used / S.mem.total);
      if (!host.offsetWidth) return;
      var m = S.mem,
        n = S.net,
        g = S.gpu;
      C.sub.textContent = V.ghz.toFixed(1) + " GHz, " + Math.round(V.ct) + " °C, " + S.cw + " W";
      C.end.innerHTML =
        '<span class="hs-2">load</span> ' +
        S.load
          .map(function (x) {
            return x.toFixed(2);
          })
          .join(" ") +
        ' <span class="hs-2">up</span> ' +
        dur(S.up) +
        ' <span class="hs-2">bat</span> ' +
        pct(V.batt) +
        " <b>" +
        pct(V.cpu) +
        "</b>";
      th.forEach(function (d, i) {
        lit(d.children[1], S.thr[i]);
        d.children[2].textContent = pct(S.thr[i]);
        d.children[3].textContent = S.tt[i] + "°";
      });
      G.sub.textContent = "RTX 5070, " + Math.round(V.gt) + " °C, " + Math.round(V.watt) + " W";
      G.end.innerHTML = "<b>" + pct(V.gpu) + "</b>";
      gk([
        ["vram", V.vram.toFixed(1) + " of 12 GB"],
        ["core", g.clk + " MHz"],
        ["memory", g.mclk + " MHz"],
        ["fan", g.fan + "%"],
        ["encoder", g.enc + "%"],
        ["decoder", g.dec + "%"],
        ["pcie in", g.rx + " MB/s"],
        ["pcie out", g.tx + " MB/s"],
      ]);
      M.end.textContent = m.total.toFixed(1) + " GB";
      [m.used, m.cached + m.free, m.cached, m.free].forEach(function (v, i) {
        mr[i].children[1].textContent = v.toFixed(1) + " GB";
        lit(mr[i].children[2], v / m.total);
      });
      mr[4].children[1].textContent = S.swap.used.toFixed(1) + " of 8 GB";
      lit(mr[4].children[2], S.swap.used / 8);
      S.disks.forEach(function (d, i) {
        var r = dr[i].children;
        r[1].textContent = gb(d.t - d.u) + " free";
        lit(r[2], d.u / d.t);
        r[3].textContent =
          gb(d.u) +
          " of " +
          gb(d.t) +
          (i > 2
            ? ""
            : ", reads " + d.r.toFixed(1) + ", writes " + d.w.toFixed(1) + " MB/s, busy " + d.b + "%");
      });
      N.sub.textContent = n.dev + ", " + n.ip;
      nk([
        ["down", "<b>" + rate(n.d) + "</b>"],
        ["top", rate(n.dp)],
        ["total", n.dt.toFixed(1) + " GB"],
        ["up", "<b>" + rate(n.u) + "</b>"],
        ["top", rate(n.up)],
        ["total", n.ut.toFixed(1) + " GB"],
      ]);
      list();
    }
    S.subs.push(function () {
      if (host._gone) return false;
      upd();
    });
    upd();
    return {
      system: S,
      focus: function () {
        B.focus({ preventScroll: true });
      },
    };
  }

  /* ── game menu: an overlay of small tools you can move, pin and close ── */
  function gameMenu(host, o) {
    o = o || {};
    host.classList.add("hs-game");
    host.hidden = false;
    var root = o.root || host,
      V = o.vitals || demoVitals(),
      S = o.system || demoSystem(V),
      scrim = el("div", "hs-scrim"),
      bar = el("div", "hs-gtabs"),
      strip = el("canvas"),
      row = el("div"),
      open = false,
      W = {},
      z = 1;
    scrim.hidden = bar.hidden = true;
    bar.append(strip, row);
    host.append(scrim, bar);
    cut(strip, "ends");
    swirl(strip, { screen: o.root, panel: bar, eye: [0.3, 0.4], seed: 57 });
    function tool(id, title, w, at, build, big) {
      var c = el("section", "hs-float" + (big ? " hs-float--big" : "")),
        h = el("header"),
        sw = el("canvas"),
        t = el("span", "hs-title", title),
        pin = el("button", "hs-x hs-pin", icon("pin")),
        b = el("div", "hs-float-b"),
        tab = el("button", "hs-gtab", '<span class="hs-menu-sm">' + title + "</span>");
      c.setAttribute("aria-label", title);
      c.style.width = w + "px";
      c.hidden = true;
      pin.setAttribute("aria-label", "pin " + title);
      pin.setAttribute("aria-pressed", "false");
      h.append(
        sw,
        t,
        pin,
        cross("close " + title, function () {
          set(id, false);
        }),
      );
      c.append(h, b);
      host.append(c);
      swirl(sw, { screen: o.root, panel: c, eye: [0.2, 0.08], seed: 20 + id.length * 9, scale: 44 });
      cut(sw, { crosshair: "slash", recorder: "two", mixer: "arrow", system: "tally" }[id] || "gap");
      var api = build(b) || {};
      pin.addEventListener("click", function () {
        x.pin = !x.pin;
        pin.setAttribute("aria-pressed", x.pin);
      });
      c.addEventListener(
        "pointerdown",
        function () {
          c.style.zIndex = ++z;
        },
        true,
      );
      h.addEventListener("pointerdown", function (e) {
        if (e.target.closest("button")) return;
        h.setPointerCapture(e.pointerId);
        var k = root.getBoundingClientRect().width / root.offsetWidth || 1,
          sx = e.clientX / k - x.x,
          sy = e.clientY / k - x.y;
        h.onpointermove = function (m) {
          x.x = clamp(m.clientX / k - sx, 0, root.offsetWidth - c.offsetWidth);
          x.y = clamp(m.clientY / k - sy, 0, root.offsetHeight - 80);
          place();
        };
        h.onpointerup = h.onpointercancel = function () {
          h.onpointermove = null;
        };
      });
      var x = (W[id] = { el: c, tab: tab, on: true, pin: false, at: at, api: api });
      function place() {
        c.style.left = x.x + "px";
        c.style.top = x.y + "px";
      }
      x.place = place;
      tab.addEventListener("click", function () {
        set(id, !x.on);
      });
      row.append(tab);
      lit2(x);
    }
    function lit2(x) {
      x.tab.setAttribute("aria-pressed", x.on);
      x.tab.firstChild.classList.toggle("hs-sel", x.on);
    }
    function set(id, on) {
      var x = W[id];
      x.on = on;
      lit2(x);
      show(x.el, on);
      id === "crosshair" && ret();
    }
    /* crosshair */
    var ret0 = el("div", "hs-reticle"),
      cs = { kind: "cross", size: 0.4 };
    ret0.hidden = true;
    host.append(ret0);
    function shape(sz) {
      var s = sz,
        g = s * 0.3;
      return (
        '<svg width="' +
        s * 2 +
        '" height="' +
        s * 2 +
        '" viewBox="' +
        [-s, -s, s * 2, s * 2].join(" ") +
        '">' +
        ["ink", "accent"]
          .map(function (c, i) {
            var w = i ? 2 : 5;
            return (
              '<g fill="none" stroke="var(--' +
              (i ? "swirl-3" : "scrim-ink") +
              ')" stroke-width="' +
              w +
              '">' +
              (cs.kind === "cross"
                ? '<path d="M' +
                  -s * 0.9 +
                  " 0H" +
                  -g +
                  "M" +
                  g +
                  " 0H" +
                  s * 0.9 +
                  "M0 " +
                  -s * 0.9 +
                  "V" +
                  -g +
                  "M0 " +
                  g +
                  "V" +
                  s * 0.9 +
                  '"/>'
                : cs.kind === "circle"
                  ? '<circle r="' + s * 0.7 + '"/><circle r="' + (i ? 0.8 : 2.2) + '"/>'
                  : '<circle r="' + s * 0.14 + '"/>') +
              "</g>"
            );
          })
          .join("") +
        "</svg>"
      );
    }
    function ret() {
      var x = W.crosshair,
        on = x && x.on && (open || x.pin),
        h = shape(10 + cs.size * 26);
      if (x) x.api.prev.innerHTML = h;
      ret0.innerHTML = h;
      ret0.hidden = !on;
    }
    tool(
      "crosshair",
      "crosshair",
      380,
      function () {
        return [40, 624];
      },
      function (b) {
        var p = el("div", "hs-unit hs-aim");
        b.append(
          p,
          choice("shape", {
            options: ["cross", "circle", "dot"],
            onChange: function (v) {
              cs.kind = v;
              ret();
            },
          }),
          slider("size", {
            value: 0.4,
            onChange: function (v) {
              cs.size = v;
              ret();
            },
          }),
        );
        return { prev: p };
      },
    );
    tool(
      "recorder",
      "recorder",
      380,
      function () {
        return [40, 104];
      },
      function (b) {
        var t0 = 0,
          iv,
          note = el("div", "hs-unit hs-small hs-2 hs-say"),
          two = function (n) {
            return ("0" + n).slice(-2);
          },
          say = function (s, idle) {
            note.className = "hs-unit hs-say " + (idle ? "hs-quiet" : "hs-small hs-2");
            note.textContent = s;
          },
          busy = null;
        function line(name, f) {
          var r = el("div", "hs-unit hs-option hs-pair", "<span>" + name + "</span>");
          ["area", "screen"].forEach(function (w) {
            var c = el("button", "hs-menu-sm", w);
            c.addEventListener("click", function () {
              if (o.onCapture) {
                toggle2(false);
                return o.onCapture(name === "record" ? "record" : "snip", w);
              }
              f(w, c);
            });
            r.append(c);
          });
          b.append(r);
        }
        line("screenshot", function (w) {
          say("saved the " + w + " to ~/pictures");
        });
        line("record", function (w, c) {
          if (busy) {
            clearInterval(iv);
            busy.classList.remove("hs-sel");
            busy.textContent = busy._w;
            busy = null;
            return say("saved to ~/videos");
          }
          busy = c;
          c._w = w;
          c.classList.add("hs-sel");
          c.textContent = "stop";
          t0 = Date.now();
          var f = function () {
            var s = Math.round((Date.now() - t0) / 1000);
            say("recording the " + w + ", " + two(Math.floor(s / 60)) + ":" + two(s % 60));
          };
          f();
          iv = setInterval(f, 1000);
        });
        var d = el(
          "button",
          "hs-row hs-option",
          '<span>open recordings</span><span class="hs-val hs-small hs-2">~/videos</span>',
        );
        d.addEventListener("click", function () {
          say("opens yazi in ~/videos");
        });
        b.append(d, note);
        say("not recording", true);
      },
    );
    tool(
      "mixer",
      "mixer",
      380,
      function () {
        return [40, 348];
      },
      function (b) {
        var io = 0,
          D = [
            {
              n: ["WH-1000XM6", "speakers", "hdmi"],
              a: [
                ["zen browser", 0.9],
                ["Wwise", 1],
                ["mpv", 0.55],
              ],
            },
            {
              n: ["WH-1000XM6 mic", "webcam mic"],
              a: [
                ["discord", 0.8],
                ["obs", 0.7],
              ],
            },
          ],
          tabs = el("div", "hs-unit hs-pair hs-pair--l"),
          list = el("div"),
          ts = ["output", "input"].map(function (n, i) {
            var t = el("button", "hs-menu-sm", n);
            t.addEventListener("click", function () {
              io = i;
              draw();
            });
            tabs.append(t);
            return t;
          });
        b.append(tabs, list);
        function draw() {
          ts.forEach(function (t, i) {
            t.classList.toggle("hs-sel", i === io);
            t.setAttribute("aria-pressed", i === io);
          });
          list.innerHTML = "";
          list.append(choice("device", { options: D[io].n }));
          list.firstChild.style.setProperty("grid-template-columns", "1fr 170px");
          D[io].a.forEach(function (a) {
            list.append(
              slider(a[0], {
                value: a[1],
                onChange: function (v) {
                  a[1] = v;
                },
              }),
            );
          });
        }
        draw();
      },
    );
    tool(
      "system",
      "system",
      1376,
      function () {
        return [Math.max(460, root.offsetWidth - 1436), 104];
      },
      function (b) {
        return systemPanel(b, { system: S });
      },
      true,
    );
    ["crosshair", "recorder", "mixer", "system"].forEach(function (k) {
      row.append(W[k].tab);
    });
    var end = el(
      "div",
      "hs-gtab hs-gend",
      '<span class="hs-title">game menu</span><span class="hs-menu-xs" style="color:var(--ink)"></span>',
    );
    clock(end.lastChild);
    row.append(end);
    function toggle2(v) {
      if (v === open) return;
      open = v;
      show(scrim, v);
      show(bar, v);
      Object.keys(W).forEach(function (k) {
        var x = W[k];
        if (v && x.x == null) {
          var p = x.at();
          x.x = p[0];
          x.y = p[1];
          x.place();
        }
        var keep = x.pin && k !== "crosshair";
        if (x.on && !(keep && isOpen(x.el))) show(x.el, v || keep);
      });
      ret();
      if (v) W.system.on && W.system.api.focus();
    }
    scrim.addEventListener("click", function () {
      toggle2(false);
      o.onClose && o.onClose();
    });
    return {
      open: function () {
        toggle2(true);
      },
      close: function () {
        toggle2(false);
      },
      isOpen: function () {
        return open;
      },
      system: S,
    };
  }
