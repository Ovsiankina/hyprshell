/* ── anti-flash: a shade between the windows and the shell. A bright window is dim in its first frame, then the shade lifts to where the eyes are fine ── */
function shade(host, o) {
  o = Object.assign({ on: false, strength: 0.6, always: false }, o);
  host.classList.add("hs-shade");
  var l = 0;
  function rest() {
    return o.on && (o.always || TH.mode === "night") ? o.strength * l * 0.55 : 0;
  }
  /* bright: how light the new picture is, 0 to 1. The shell measures it, and remembers it for each window */
  function meet(bright) {
    l = clamp((bright - 0.35) / 0.65, 0, 1);
    var r = rest();
    host.style.transition = "none";
    host.style.opacity = r ? Math.min(0.92, r * 1.75) : 0;
    if (!r) return;
    void host.offsetWidth;
    host.style.transition = "";
    host.style.opacity = r;
  }
  function set(k) {
    Object.assign(o, k);
    host.style.opacity = rest();
  }
  theme.on(function () {
    host.style.opacity = rest();
  });
  return {
    meet: meet,
    set: set,
    get on() {
      return o.on;
    },
  };
}
/* a ring of 60 dots. What is done is joined into one line, the rest waits as single small dots. */
function ring(size) {
  var N = 60,
    c = size / 2,
    r = c - 7,
    e = el("div", "hs-ring"),
    s = "",
    i,
    C = 2 * Math.PI * r;
  for (i = 0; i < N; i++) {
    var a = (i / N) * 2 * Math.PI - Math.PI / 2;
    s +=
      '<circle class="d" cx="' +
      (c + r * Math.cos(a)).toFixed(2) +
      '" cy="' +
      (c + r * Math.sin(a)).toFixed(2) +
      '" r="' +
      (i % 15 ? 2 : 3.2) +
      '"/>';
  }
  e.innerHTML =
    '<svg width="' +
    size +
    '" height="' +
    size +
    '" viewBox="0 0 ' +
    size +
    " " +
    size +
    '" aria-hidden="true">' +
    s +
    '<circle class="a" cx="' +
    c +
    '" cy="' +
    c +
    '" r="' +
    r +
    '" transform="rotate(-90 ' +
    c +
    " " +
    c +
    ')"/><circle class="h" r="6"/></svg>';
  var A = e.querySelector(".a"),
    h = e.querySelector(".h");
  e.setAttribute("role", "progressbar");
  e.setAttribute("aria-valuemin", 0);
  e.setAttribute("aria-valuemax", 100);
  e.style.width = e.style.height = size + "px";
  return {
    el: e,
    set: function (v) {
      v = clamp(v, 0, 1);
      var a = v * 2 * Math.PI - Math.PI / 2;
      A.style.strokeDasharray = v * C + " " + C;
      A.style.opacity = v ? 1 : 0;
      h.setAttribute("cx", c + r * Math.cos(a));
      h.setAttribute("cy", c + r * Math.sin(a));
      e.setAttribute("aria-valuenow", Math.round(v * 100));
    },
  };
}
/* a clock with a ring around it: how much of the round is done. For the stopwatch it is the minute. The control menu and the bar show the same one. */
function timerView(o) {
  var box = el("div"),
    iv = 0;
  var T = TIMER,
    kinds = el("div", "hs-unit hs-pair hs-kinds"),
    row = el("div", "hs-unit hs-dial"),
    R1 = ring(150),
    face = el("b", "hs-title"),
    sub = el("span", "hs-small hs-2"),
    side = el("div", "hs-dial-s"),
    mid = el("div", "hs-dial-m"),
    go = el("button", "hs-menu-sm"),
    b2 = el("button", "hs-menu-sm"),
    re = el("button", "hs-menu-sm", "reset"),
    K = ["pomodoro", "stopwatch"].map(function (k) {
      var b = el("button", "hs-menu-sm", k);
      b.addEventListener("click", function () {
        T.use(k);
      });
      kinds.append(b);
      return b;
    }),
    pace = choice("rhythm", {
      options: Object.keys(RHYTHMS),
      index: Object.keys(RHYTHMS).indexOf(T.rhythm),
      onChange: function (v) {
        T.pace(v);
      },
    }),
    seen = "";
  go.addEventListener("click", function () {
    T.toggle();
  });
  b2.addEventListener("click", function () {
    T.kind === "stopwatch" ? T.lap() : T.skip();
  });
  re.addEventListener("click", function () {
    T.reset();
  });
  R1.el.append(face, sub);
  side.append(mid, go, b2, re);
  row.append(R1.el, side);
  box.append(kinds, row);
  if (o && o.pace) box.append(pace);
  function hand(sw) {
    var ms = T.elapsed();
    face.textContent = sw ? lapText(ms) : T.text;
    R1.set(sw ? (ms % 60000) / 60000 : T.over ? 1 : 1 - T.left / T.span());
  }
  function p() {
    if (!face.isConnected && face._was) return false;
    face._was = face.isConnected;
    var sw = T.kind === "stopwatch";
    K.forEach(function (b, i) {
      var on = !!i === sw;
      b.classList.toggle("hs-sel", on);
      b.setAttribute("aria-pressed", on);
    });
    hand(sw);
    R1.el.classList.toggle("over", T.over && !sw);
    R1.el.classList.toggle("still", !T.running && !T.over);
    R1.el.classList.toggle("sw", sw);
    go.textContent =
      T.over && !sw
        ? "start " +
          T.phase((T.step + 1) % 8)
            .split(" ")
            .pop()
        : T.running
          ? "pause"
          : "start";
    b2.textContent = sw ? "lap" : "skip";
    b2.hidden = T.over && !sw;
    b2.disabled = sw && !T.running;
    pace.style.setProperty("visibility", sw ? "hidden" : "");
    sub.textContent = sw ? "" : T.over ? T.phase() + " is over" : T.phase();
    var k = sw ? "s" + T.laps.length : [T.step, T.over].join();
    if (k !== seen) {
      seen = k;
      mid.classList.toggle("laps", sw);
      mid.innerHTML = sw
        ? T.laps.length
          ? T.laps
              .map(function (l, i) {
                return (
                  "<div><span>" +
                  (T.laps.length - i) +
                  "</span><b>" +
                  lapText(l - (T.laps[i + 1] || 0)) +
                  "</b></div>"
                );
              })
              .join("")
          : '<span class="hs-small hs-2">no laps yet</span>'
        : rounds(T) + '<span class="hs-small hs-2">round ' + ((T.step >> 1) + 1) + " of 4</span>";
    }
  }
  T.on(p);
  clearInterval(iv);
  iv = setInterval(function () {
    if (!face.isConnected) return clearInterval(iv);
    if (T.kind === "stopwatch" && T.running && face.offsetWidth) hand(true);
  }, 100);
  return box;
}

/* ── answers: headings, lists, tables, quotes, links and code. Small, and safe: every text is escaped first ── */
var WORDS =
  /^(use|fn|let|mut|pub|if|else|for|while|match|return|struct|enum|impl|mod|const|import|from|def|class|function|var|in|do|done|then|fi|sudo|bind|true|false|null|self)$/;
function lights(s) {
  return s
    .split("\n")
    .map(function (l) {
      var out = "",
        m,
        re =
          /(#[^!\[{].*$|#$|\/\/.*$)|("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|(\b\d[\w.]*)|([A-Za-z_][\w-]*)|([\s\S])/g;
      while ((m = re.exec(l))) {
        var c = m[1]
          ? "note"
          : m[2] || m[3]
            ? "text"
            : m[4]
              ? WORDS.test(m[4])
                ? "word"
                : l[re.lastIndex] === "(" ||
                    (!l.slice(0, m.index).trim() && /^[a-z]/.test(m[4]) && l[re.lastIndex] === " ")
                  ? "name"
                  : ""
              : "";
        out += c ? '<i class="' + c + '">' + esc(m[0]) + "</i>" : esc(m[0]);
      }
      return out;
    })
    .join("\n");
}
function inline(s) {
  return esc(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
    .replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>');
}
function markdown(host, text, o) {
  o = o || {};
  var L = text.split("\n"),
    i = 0,
    box;
  host.innerHTML = "";
  host.classList.add("hs-md");
  function add(t, h, c) {
    var e = el(t, c, h);
    host.append(e);
    return e;
  }
  while (i < L.length) {
    var l = L[i],
      m;
    if ((m = /^```(\w*)/.exec(l))) {
      var c = [];
      i++;
      while (i < L.length && !/^```/.test(L[i])) c.push(L[i++]);
      i++;
      code(m[1] || "text", c.join("\n"));
      continue;
    }
    if ((m = /^(#{1,3}) (.*)/.exec(l)))
      add("div", esc(m[2].toLowerCase()), m[1].length === 1 ? "hs-title" : "hs-head");
    else if (/^> /.test(l)) {
      box = [];
      while (/^> /.test(L[i] || "")) box.push(L[i++].slice(2));
      add("blockquote", inline(box.join(" ")));
      continue;
    } else if (/^(-|\d+\.) /.test(l)) {
      var n = /^\d/.test(l);
      box = add(n ? "ol" : "ul");
      while (/^(-|\d+\.) /.test(L[i] || ""))
        box.append(el("li", "", inline(L[i++].replace(/^(-|\d+\.) /, ""))));
      continue;
    } else if (/^\|/.test(l)) {
      box = add("table");
      var r = 0;
      while (/^\|/.test(L[i] || "")) {
        if (!/^\|[\s:|-]+\|?$/.test(L[i])) {
          box.append(
            el(
              "tr",
              "",
              L[i]
                .replace(/^\||\|$/g, "")
                .split("|")
                .map(function (x) {
                  return (r ? "<td>" : "<th>") + inline(x.trim()) + (r ? "</td>" : "</th>");
                })
                .join(""),
            ),
          );
          r++;
        }
        i++;
      }
      continue;
    } else if (l.trim()) {
      box = [l];
      while (L[i + 1] && !/^([-#>|]|\d+\.|```)/.test(L[i + 1])) box.push(L[++i]);
      add("p", inline(box.join(" ")));
    }
    i++;
  }
  function code(lang, s) {
    var b = el("div", "hs-code"),
      h = el("header", "", "<span>" + esc(lang) + "</span>"),
      cp = el("button", "hs-menu-xs", "copy"),
      p = el("pre", "", lights(s));
    cp.addEventListener("click", function () {
      copyText(s);
      cp.textContent = "copied";
      setTimeout(function () {
        cp.textContent = "copy";
      }, 1200);
    });
    if (o.onRun && /^(sh|bash|zsh|fish)$/.test(lang)) {
      var rn = el("button", "hs-menu-xs", "run");
      rn.addEventListener("click", function () {
        o.onRun(s);
      });
      h.append(rn);
    }
    h.append(cp);
    b.append(h, p);
    p.tabIndex = 0;
    host.append(b);
  }
}
function copyText(s) {
  try {
    var p = navigator.clipboard && navigator.clipboard.writeText(s);
    p && p.catch(function () {});
  } catch (e) {}
}
/* code always stands on the dark ground, so its inks are measured against that */
theme.on(function () {
  var w = token("well", "#1B1026"),
    c = function (n, v) {
      ROOT.style.setProperty("--code-" + n, readable(v, [w], 5));
    };
  c("word", token("accent-fill", "#6F1FD0"));
  c("name", token("swirl-2", "#12B5CE"));
  c("text", token("swirl-3", "#FFD91F"));
  c("note", token("on-well-2", "#A79BB8"));
});
var MODELS = [
  [
    ["claude opus 5.6", "for hard questions"],
    ["claude sonnet 5.6", "for most things"],
    ["claude haiku 5.5", "quick"],
    ["qwen3 8b", "on this pc"],
  ],
  [
    ["gemma3 12b", "on this pc, loads in 6 s"],
    ["qwen3 4b", "on this pc, small and quick"],
    ["claude opus 5.5", "the one before"],
  ],
];
var TOOLS = [
  ["web", "search the web", 1, "look"],
  ["files", "read my files", 1, "folder"],
  ["screen", "see the screen", 0, "camera"],
  ["settings", "change shell settings", 1, "tool"],
  ["run", "run commands", 1, "keys"],
];
var CHATS = [
  { t: "why the fan is loud", w: "today", h: "20:12" },
  { t: "swirl shader in wgsl", w: "today", h: "14:03" },
  { t: "snapper before updates", w: "yesterday", h: "22:40" },
  { t: "a script that renames photos", w: "yesterday", h: "18:15" },
  { t: "keyboard with no num pad", w: "older", h: "19 dec" },
  { t: "hyprland window rules", w: "older", h: "12 dec" },
];
