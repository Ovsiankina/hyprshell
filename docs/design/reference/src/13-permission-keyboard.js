/* ── a password field like the one on the lockscreen: a shape for each letter ── */
function secret(o) {
  var f = el("form", "hs-lock-field hs-secret hs-unit"),
    i = el("input", "hs-in"),
    s = el("div", "hs-lock-shapes", "<div></div>"),
    c = el("i", "hs-lock-caret"),
    T = [],
    held = false,
    SP = 48;
  s.setAttribute("aria-hidden", "true");
  i.type = "text";
  i.autocomplete = "off";
  i.spellcheck = false;
  i.placeholder = "password";
  i.setAttribute("aria-label", "password");
  i.setAttribute("autocapitalize", "off");
  i.setAttribute("data-1p-ignore", "");
  i.setAttribute("data-lpignore", "true");
  f.append(i, s, c);
  function put() {
    var n = T.length,
      max = Math.max(3, Math.floor((s.offsetWidth - 6) / SP) || 7);
    s.firstChild.style.transform = n > max ? "translateX(" + (max - n) * SP + "px)" : "";
    c.style.transform = "translateX(" + (n && !held ? Math.min(n, max) * SP + 1 : 0) + "px)";
    c.hidden = held;
    i.placeholder = held ? "" : "password";
    s.classList.toggle("wait", held);
  }
  function add() {
    var near = T.slice(-8).map(function (x) {
        return x.n;
      }),
      n;
    do n = SHAPENAMES[Math.floor(R() * SHAPENAMES.length)];
    while (near.indexOf(n) >= 0);
    var e = el("span", "in", pwShape(n, 40));
    s.firstChild.append(e);
    T.push({ n: n, e: e });
  }
  function clear() {
    T = [];
    held = false;
    s.firstChild.innerHTML = "";
    i.value = "";
    put();
  }
  i.addEventListener("input", function () {
    if (held) clear();
    while (T.length < i.value.length) add();
    while (T.length > i.value.length) T.pop().e.remove();
    put();
    o.onType && o.onType();
  });
  i.addEventListener("select", function () {
    i.setSelectionRange(i.value.length, i.value.length);
  });
  f.addEventListener("submit", function (e) {
    e.preventDefault();
    if (!i.value || held) return;
    var v = i.value;
    i.value = "";
    held = true;
    put();
    o.onEnter(v);
  });
  return {
    el: f,
    clear: clear,
    focus: function () {
      i.focus({ preventScroll: true });
    },
    send: function () {
      f.requestSubmit ? f.requestSubmit() : f.dispatchEvent(new Event("submit", { cancelable: true }));
    },
    get empty() {
      return !T.length;
    },
  };
}
/* ── permission: a program asks for more than you have. It hangs from the top edge: paint, who wants what, then your answer ── */
function permission(host, o) {
  o = Object.assign(
    {
      tries: 3,
      check: function (p, done) {
        setTimeout(function () {
          done(p.length > 3);
        }, 600);
      },
    },
    o,
  );
  host.classList.add("hs-perm");
  host.hidden = true;
  host.setAttribute("role", "dialog");
  host.setAttribute("aria-label", "permission");
  var scr = el("div", "hs-scrim"),
    card = el("div", "hs-ask4"),
    T = el("div", "hs-ask4-t"),
    P = el("div", "hs-ask4-p"),
    c = el("canvas"),
    A = el(
      "div",
      "hs-ask4-a hs-unit",
      '<span class="hs-tile"></span><div class="hs-want"></div><div class="hs-small hs-2 hs-act"></div>',
    ),
    B = el("div", "hs-ask4-b"),
    name = el("span", "hs-title"),
    from = el("span", "hs-small hs-2"),
    cap = el("span", "hs-caption"),
    no = el("button", "hs-menu-sm", "cancel"),
    yes = el("button", "hs-menu-sm", "allow"),
    more = el("span", "hs-caption hs-more"),
    left = o.tries,
    q = [],
    now = null,
    F = secret({
      onEnter: go,
      onType: function () {
        cap.hidden = true;
      },
    });
  P.append(c);
  swirl(c, { screen: o.root, panel: T, eye: [0.3, 0.3], seed: 33, scale: 54 });
  cut(P, "slash");
  T.append(P, name, from, more, cap);
  B.append(F.el, no, yes);
  card.append(T, A, B);
  host.append(scr, card);
  function go(v) {
    var my = now;
    o.check(v, function (ok) {
      if (now !== my) return;
      F.clear();
      if (ok) return end(true);
      left--;
      if (left < 1) return end(false);
      cap.hidden = false;
      cap.textContent = "wrong password, " + left + (left > 1 ? " tries" : " try") + " left";
    });
  }
  function next() {
    now = q.shift();
    left = o.tries;
    cap.hidden = true;
    F.clear();
    var h = A.children;
    name.textContent = now.app;
    from.textContent = now.from ? "from " + now.from : "";
    h[0].textContent = now.app[0];
    h[1].textContent = now.wants;
    h[2].textContent = now.id + ", as " + (now.as || "root");
    wait();
  }
  function wait() {
    more.textContent = q.length ? q.length + " more waiting" : "";
  }
  function end(ok) {
    var was = now;
    now = null;
    o.onAnswer && o.onAnswer(ok, was);
    if (q.length) {
      next();
      F.focus();
    } else {
      if (host.contains(document.activeElement)) document.activeElement.blur();
      show(scr, false);
      show(card, false, {
        done: function () {
          if (!now) host.hidden = true;
        },
      });
    }
  }
  no.addEventListener("click", function () {
    end(false);
  });
  yes.addEventListener("click", function () {
    F.empty ? F.focus() : F.send();
  });
  host.addEventListener("keydown", function (e) {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      end(false);
    }
    if (e.key === "Tab" && !e.shiftKey && document.activeElement === yes) {
      e.preventDefault();
      F.focus();
    }
  });
  scr.hidden = card.hidden = true;
  return {
    ask: function (r) {
      q.push(r);
      if (now) return wait();
      next();
      host.hidden = false;
      show(scr, true);
      show(card, true);
      F.focus();
    },
    isOpen: function () {
      return !!now;
    },
    close: function () {
      if (now) end(false);
    },
  };
}

/* ── on-screen keyboard: rises from behind the bar. Swiss french. What a modifier does is on the keys at once ── */
var LAYOUT = {
  "ch fr": [
    "§°| 1+¦ 2\"@ 3*# 4ç 5% 6&¬ 7/| 8(¢ 9) 0= '?´ ^`~",
    "q w e€ r t z u i o p èü[ ¨!]",
    "a s d f g h j k l éö àä{ $£}",
    "<>\\ y x c v b n m ,; .: -_",
  ],
  us: [
    "`~ 1! 2@ 3# 4$ 5% 6^ 7& 8* 9( 0) -_ =+",
    "q w e r t y u i o p [{ ]}",
    "a s d f g h j k l ;: '\" \\|",
    "<> z x c v b n m ,< .> /?",
  ],
};
var DEAD = { "^": "\u0302", "`": "\u0300", "´": "\u0301", "¨": "\u0308", "~": "\u0303" };
function keyboard(host, o) {
  o = Object.assign({ layout: "ch fr" }, o);
  host.classList.add("hs-lift", "hs-keys");
  host.setAttribute("aria-label", "keyboard");
  var a = el("canvas"),
    G = el("div", "hs-keys-g"),
    b = el("canvas"),
    M = { shift: 0, ctrl: 0, altgr: 0, alt: 0, super: 0, caps: 0, fn: 0 },
    B = {},
    K = [],
    dead = "",
    tm = 0,
    rep = 0;
  host.append(a, G, b);
  cut(a, "gap", "down");
  cut(b, "rake", "up");
  swirl(a, { screen: o.root, panel: host, eye: [0.05, 0.4], seed: 71, scale: 44 });
  swirl(b, { screen: o.root, panel: host, eye: [0.95, 0.6], seed: 12, scale: 44 });
  function key(w, cls, down) {
    var k = el("button", "hs-key" + (cls ? " " + cls : ""));
    k.tabIndex = -1;
    k.style.gridColumn = "span " + Math.round(w * 4);
    k.addEventListener("pointerdown", function (e) {
      e.preventDefault();
      k.setPointerCapture(e.pointerId);
      k.classList.add("down");
      down(k);
    });
    ["pointerup", "pointercancel"].forEach(function (n) {
      k.addEventListener(n, function () {
        k.classList.remove("down");
        clearTimeout(tm);
        clearInterval(rep);
      });
    });
    k.addEventListener("click", function (e) {
      if (!e.detail) down(k);
    });
    G.append(k);
    return k;
  }
  function held(f) {
    return function () {
      f();
      clearTimeout(tm);
      clearInterval(rep);
      tm = setTimeout(function () {
        rep = setInterval(f, 34);
      }, 380);
    };
  }
  /* a tap holds it for one letter, a second tap locks it, a third lets go */
  function mod(n, w, label) {
    var k = key(w, "word", function () {
      M[n] = n === "caps" || n === "fn" ? (M[n] ? 0 : 2) : (M[n] + 1) % 3;
      paint();
    });
    k.innerHTML = "<span>" + label + "</span>";
    (B[n] = B[n] || []).push(k);
  }
  function word(w, html, name, act) {
    var k = key(
      w,
      "word",
      held(function () {
        act ? act() : press(name);
      }),
    );
    k.innerHTML = "<span>" + html + "</span>";
    k.setAttribute("aria-label", name);
    return k;
  }
  function build() {
    G.innerHTML = "";
    K = [];
    B = {};
    var L = LAYOUT[o.layout],
      row = function (n) {
        L[n].split(" ").forEach(function (s) {
          var c = Array.from(s),
            k = key(
              1,
              "",
              held(function () {
                letter(k);
              }),
            );
          k.c = [c[0], c[1] || c[0].toUpperCase(), c[2] || ""];
          K.push(k);
        });
      };
    row(0);
    word(2, icon("prev") + "&nbsp;delete", "Backspace");
    word(1.5, "tab", "Tab");
    row(1);
    word(1.5, "del", "Delete");
    mod("caps", 1.5, "caps");
    row(2);
    word(1.5, "enter", "Enter");
    mod("shift", 1.25, "shift");
    row(3);
    mod("shift", 2.75, "shift");
    mod("ctrl", 1.5, "ctrl");
    mod("fn", 1, "fn");
    mod("super", 1.25, "super");
    mod("alt", 1, "alt");
    var sp = key(
      3.75,
      "space",
      held(function () {
        type(" ");
      }),
    );
    sp.innerHTML = "<span>" + esc(o.layout) + "</span>";
    sp.setAttribute("aria-label", "space");
    mod("altgr", 1.5, "alt gr");
    word(1, icon("prev"), "ArrowLeft");
    word(1, icon("up"), "ArrowUp");
    word(1, icon("down"), "ArrowDown");
    word(1, icon("next"), "ArrowRight");
    var h = key(1, "word", function () {
      o.onClose && o.onClose();
    });
    h.innerHTML = "<span>hide</span>";
    h.setAttribute("aria-label", "hide the keyboard");
    paint();
  }
  function level() {
    return M.altgr ? 2 : (M.shift ? 1 : 0) ^ (M.caps ? 1 : 0);
  }
  function face(k) {
    var l = level(),
      i = K.indexOf(k);
    if (M.fn && i < 12) return "F" + (i + 1);
    if (l === 1 && !M.shift && k.c[0].toUpperCase() !== k.c[1]) l = 0;
    return k.c[l];
  }
  function paint() {
    K.forEach(function (k) {
      var f = face(k);
      k.innerHTML =
        "<span>" + esc(f) + "</span>" + (!M.altgr && !M.fn && k.c[2] ? "<i>" + esc(k.c[2]) + "</i>" : "");
      k.classList.toggle("dead", !!dead && f === dead);
      k.disabled = !f;
      k.setAttribute("aria-label", f || "nothing");
    });
    Object.keys(B).forEach(function (n) {
      B[n].forEach(function (k) {
        k.dataset.held = M[n] ? (M[n] === 2 ? "lock" : "once") : "";
        k.setAttribute("aria-pressed", !!M[n]);
      });
    });
  }
  function spent() {
    var any = 0;
    Object.keys(M).forEach(function (n) {
      if (M[n] === 1) {
        M[n] = 0;
        any = 1;
      }
    });
    if (any) paint();
  }
  function letter(k) {
    var f = face(k);
    if (!f) return;
    if (M.fn) return press(f);
    if (M.ctrl || M.alt || M.super) return press(f);
    if (DEAD[f] && o.layout !== "us" && !dead) {
      dead = f;
      M.shift = M.shift === 1 ? 0 : M.shift;
      M.altgr = M.altgr === 1 ? 0 : M.altgr;
      return paint();
    }
    if (dead) {
      f = (f + DEAD[dead]).normalize("NFC");
      if (f.length > 1) f = dead + f[0];
      dead = "";
      paint();
    }
    type(f);
  }
  /* into whatever has the focus: the keys never take it */
  function field() {
    var e = document.activeElement;
    return e && /INPUT|TEXTAREA/.test(e.tagName) && !e.readOnly ? e : null;
  }
  function type(t) {
    spent();
    if (o.onType) o.onType(t);
    var e = field();
    if (!e) return;
    e.setRangeText(t, e.selectionStart, e.selectionEnd, "end");
    e.dispatchEvent(new Event("input", { bubbles: true }));
  }
  function press(n) {
    var mods = Object.keys(M).filter(function (m) {
      return M[m] && m !== "caps" && m !== "fn";
    });
    spent();
    o.onKey && o.onKey(n, mods);
    var e = field();
    if (!e) return;
    var s = e.selectionStart,
      z = e.selectionEnd,
      L = e.value.length;
    if (n === "Backspace" || n === "Delete") {
      if (s === z) n === "Backspace" ? (s = Math.max(0, s - 1)) : (z = Math.min(L, z + 1));
      if (s !== z) {
        e.setRangeText("", s, z, "end");
        e.dispatchEvent(new Event("input", { bubbles: true }));
      }
    } else if (n === "Enter" && e.tagName === "TEXTAREA") type("\n");
    else if (
      e.dispatchEvent(new KeyboardEvent("keydown", { key: n, bubbles: true, cancelable: true })) &&
      (n === "ArrowLeft" || n === "ArrowRight")
    ) {
      s = clamp(s + (n === "ArrowLeft" ? -1 : 1), 0, L);
      e.setSelectionRange(s, s);
    }
    if (n === "Enter" && e.form && e.form.requestSubmit) e.form.requestSubmit();
  }
  build();
  return {
    layout: function (n) {
      if (LAYOUT[n]) {
        o.layout = n;
        build();
      }
    },
    hold: function (n) {
      M[n] = 1;
      paint();
    },
    press: press,
  };
}
