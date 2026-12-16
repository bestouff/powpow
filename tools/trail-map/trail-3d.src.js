/* Mini-plan 3D de l'accueil : le relief de la station, drapé de la vue du plan 3D,
   tourne légèrement au défilement de la page. Les tracés, les étiquettes et les points
   d'ouverture restent ceux du SVG rendu par le serveur : on les déplace pour qu'ils suivent.
   Généré depuis le plan 3D (/plan/) ; les données sont en fin de fichier. */
(function () {
  "use strict";
  var DATA = __DATA__;

  function start(frame) {
    var svg = frame.querySelector(".trail-map-svg");
    var img = frame.querySelector(".trail-map-bg");
    if (!svg || !img) return;
    var canvas = document.createElement("canvas");
    canvas.className = "trail-map-3d";
    canvas.setAttribute("aria-hidden", "true");
    var gl = canvas.getContext("webgl", { antialias: true, alpha: true, premultipliedAlpha: false, depth: false });
    if (!gl) return;
    var stopped = false;
    var original = Array.from(svg.querySelectorAll("[data-i]")).map(function (el) {
      return { el: el, attributes: ["d", "cx", "cy", "transform"].map(function (name) {
        return [name, el.getAttribute(name)];
      }) };
    });
    function fallback() {
      stopped = true;
      cancelAnimationFrame(raf);
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
      frame.classList.remove("is-3d");
      canvas.remove();
      original.forEach(function (saved) {
        saved.attributes.forEach(function (attribute) {
          if (attribute[1] === null) saved.el.removeAttribute(attribute[0]);
          else saved.el.setAttribute(attribute[0], attribute[1]);
        });
      });
    }
    canvas.addEventListener("webglcontextlost", fallback, { once: true });

    // ── Relief ────────────────────────────────────────────────────────────
    var nx = DATA.nx, nz = DATA.nz, box = DATA.box;
    var raw = atob(DATA.h), heights = new Float32Array(nx * nz);
    for (var k = 0; k < nx * nz; k++) {
      heights[k] = DATA.hmin + (raw.charCodeAt(2 * k) | (raw.charCodeAt(2 * k + 1) << 8)) / 10;
    }
    var pos = new Float32Array(nx * nz * 3);
    for (var j = 0; j < nz; j++) for (var i = 0; i < nx; i++) {
      var v = j * nx + i;
      pos[3 * v] = box[0] + (box[1] - box[0]) * i / (nx - 1);
      pos[3 * v + 1] = heights[v];
      pos[3 * v + 2] = box[2] + (box[3] - box[2]) * j / (nz - 1);
    }
    // Coordonnées de texture : où chaque point du relief apparaissait dans la vue capturée.
    var PV0 = DATA.pv, VW0 = DATA.view[0], VH0 = DATA.view[1], E = DATA.ext;
    var uvs = new Float32Array(nx * nz * 2);
    for (v = 0; v < nx * nz; v++) {
      var px = pos[3 * v], py = pos[3 * v + 1], pz = pos[3 * v + 2];
      var X = PV0[0] * px + PV0[4] * py + PV0[8] * pz + PV0[12];
      var Y = PV0[1] * px + PV0[5] * py + PV0[9] * pz + PV0[13];
      var Wc = PV0[3] * px + PV0[7] * py + PV0[11] * pz + PV0[15];
      uvs[2 * v] = (((X / Wc) + 1) * 0.5 * VW0 - E[0]) / E[2];
      uvs[2 * v + 1] = ((1 - Y / Wc) * 0.5 * VH0 - E[1]) / E[3];
    }
    // Le relief est dessiné du fond vers l'avant (ordre des lignes ci-dessous, la caméra
    // regardant vers -x et -z) : pas besoin de tampon de profondeur, peu précis sur mobile.
    var idx = new Uint16Array((nx - 1) * (nz - 1) * 6), t = 0;
    for (j = 0; j < nz - 1; j++) for (i = 0; i < nx - 1; i++) {
      var a = j * nx + i, b = a + 1, c = a + nx, d = c + 1;
      idx[t++] = a; idx[t++] = c; idx[t++] = b; idx[t++] = b; idx[t++] = c; idx[t++] = d;
    }

    // ── Matrices ──────────────────────────────────────────────────────────
    // PV : caméra du plan 3D au moment de la capture (colonne-major, comme three.js).
    // On fait tourner le monde autour du centre de la station au lieu de déplacer la caméra.
    var PV = DATA.pv, VW = DATA.view[0], VH = DATA.view[1], crop = DATA.crop, ext = DATA.ext;
    var cx = 0, cy = 0, cz = 0, n = 0;
    DATA.items.forEach(function (it) { it.p.forEach(function (p) { cx += p[0]; cy += p[1]; cz += p[2]; n++; }); });
    cx /= n; cy /= n; cz /= n;
    function mul(A, B) { // A·B, colonne-major 4×4
      var R = new Array(16);
      for (var r = 0; r < 4; r++) for (var q = 0; q < 4; q++) {
        R[q * 4 + r] = A[r] * B[q * 4] + A[4 + r] * B[q * 4 + 1] + A[8 + r] * B[q * 4 + 2] + A[12 + r] * B[q * 4 + 3];
      }
      return R;
    }
    // Axe horizontal de la caméra, pour l'inclinaison : la première ligne de PV donne x écran.
    var rx = PV[0], rz = PV[8], rl = Math.hypot(rx, rz) || 1; rx /= rl; rz /= rl;
    function world(yaw, tilt) {
      var cyw = Math.cos(yaw), syw = Math.sin(yaw);
      var Ry = [cyw, 0, -syw, 0, 0, 1, 0, 0, syw, 0, cyw, 0, 0, 0, 0, 1];
      // Rotation d'angle tilt autour de l'axe (rx, 0, rz)
      var c = Math.cos(tilt), s = Math.sin(tilt), C = 1 - c, x = rx, z = rz;
      var Rt = [c + x * x * C, z * s, x * z * C, 0, -z * s, c, x * s, 0, x * z * C, -x * s, c + z * z * C, 0, 0, 0, 0, 1];
      var T1 = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, cx, cy, cz, 1];
      var T0 = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -cx, -cy, -cz, 1];
      return mul(T1, mul(Rt, mul(Ry, T0)));
    }
    // Recadrage : la zone « crop » de la vue d'origine devient tout le canevas.
    var sx = VW / crop[2], sy = VH / crop[3];
    var ox = (VW - 2 * crop[0] - crop[2]) / crop[2], oy = -(VH - 2 * crop[1] - crop[3]) / crop[3];
    var CROP = [sx, 0, 0, 0, 0, sy, 0, 0, 0, 0, 1, 0, ox, oy, 0, 1];

    // ── Shaders ───────────────────────────────────────────────────────────
    function shader(type, src) {
      var s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
      return s;
    }
    var prog = gl.createProgram();
    gl.attachShader(prog, shader(gl.VERTEX_SHADER,
      "attribute vec3 p;attribute vec2 t;uniform mat4 M;varying vec2 uv;" +
      "void main(){uv=t;gl_Position=M*vec4(p,1.);}"));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER,
      "#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n" +
      "uniform sampler2D tex;varying vec2 uv;" +
      "void main(){vec2 e=min(uv,1.-uv);float a=smoothstep(0.,.03,min(e.x,e.y));" +
      "gl_FragColor=vec4(texture2D(tex,clamp(uv,0.,1.)).rgb,a);}"));
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;
    gl.useProgram(prog);
    var buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buf); gl.bufferData(gl.ARRAY_BUFFER, pos, gl.STATIC_DRAW);
    var ib = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    var loc = gl.getAttribLocation(prog, "p"); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0);
    var tb = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, tb); gl.bufferData(gl.ARRAY_BUFFER, uvs, gl.STATIC_DRAW);
    var tl = gl.getAttribLocation(prog, "t"); gl.enableVertexAttribArray(tl); gl.vertexAttribPointer(tl, 2, gl.FLOAT, false, 0, 0);
    var uM = gl.getUniformLocation(prog, "M");
    var tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

    // ── Superposition SVG ─────────────────────────────────────────────────
    var S = DATA.scale;
    function project(M, p) {
      var x = p[0], y = p[1], z = p[2];
      var X = M[0] * x + M[4] * y + M[8] * z + M[12], Y = M[1] * x + M[5] * y + M[9] * z + M[13], W = M[3] * x + M[7] * y + M[11] * z + M[15];
      return [((X / W + 1) * 0.5 * VW - crop[0]) * S, ((1 - Y / W) * 0.5 * VH - crop[1]) * S];
    }
    function along(q, f) {
      var L = [0], i;
      for (i = 1; i < q.length; i++) L.push(L[i - 1] + Math.hypot(q[i][0] - q[i - 1][0], q[i][1] - q[i - 1][1]));
      var goal = L[L.length - 1] * f;
      for (i = 1; i < q.length; i++) if (L[i] >= goal) {
        var u = (goal - L[i - 1]) / ((L[i] - L[i - 1]) || 1);
        return [q[i - 1][0] + (q[i][0] - q[i - 1][0]) * u, q[i - 1][1] + (q[i][1] - q[i - 1][1]) * u];
      }
      return q[q.length - 1];
    }
    var byIndex = {};
    svg.querySelectorAll("[data-i]").forEach(function (el) {
      (byIndex[el.getAttribute("data-i")] = byIndex[el.getAttribute("data-i")] || []).push(el);
    });
    // Décalage des étiquettes « top » et « front » par rapport à leur point d'ancrage, lu dans le SVG.
    function anchorOffset(name, p3) {
      var g = (byIndex[name] || [])[0]; if (!g) return null;
      var r = g.querySelector("rect"), base = project(PV, p3);
      return { g: g, dx: +r.getAttribute("x") + r.getAttribute("width") / 2 - base[0], dy: +r.getAttribute("y") + 14 - base[1] };
    }
    var anchors = [anchorOffset("top", DATA.top), anchorOffset("front", DATA.front)];
    var anchorPts = [DATA.top, DATA.front];
    function overlay(M) {
      DATA.items.forEach(function (it, i) {
        var q = it.p.map(function (p) { return project(M, p); });
        var d = "M" + q.map(function (p) { return p[0].toFixed(1) + " " + p[1].toFixed(1); }).join("L");
        (byIndex[i] || []).forEach(function (el) {
          if (el.tagName === "path") el.setAttribute("d", d);
          else if (el.tagName === "circle") { var c = along(q, it.dot); el.setAttribute("cx", c[0].toFixed(1)); el.setAttribute("cy", c[1].toFixed(1)); }
          else if (el.tagName === "g" && it.tag) {
            var a = along(q, it.tag[0]);
            place(el, a[0] + it.tag[1], a[1] + it.tag[2]);
          }
        });
      });
      anchors.forEach(function (an, k) {
        if (!an) return;
        var b = project(M, anchorPts[k]);
        place(an.g, b[0] + an.dx, b[1] + an.dy);
      });
    }
    var VBW = svg.viewBox.baseVal.width, VBH = svg.viewBox.baseVal.height;
    function place(g, x, y) { // centre voulu (x, y) ; l'étiquette reste entière dans le cadre
      var r = g.querySelector("rect"), w = +r.getAttribute("width"), c = g._x0 = g._x0 || centre(g);
      x = Math.max(w / 2 + 4, Math.min(VBW - w / 2 - 4, x)); y = Math.max(18, Math.min(VBH - 18, y));
      g.setAttribute("transform", "translate(" + (x - c[0]).toFixed(1) + " " + (y - c[1]).toFixed(1) + ")");
    }
    function centre(g) { var r = g.querySelector("rect"); return [+r.getAttribute("x") + r.getAttribute("width") / 2, +r.getAttribute("y") + 14]; }

    // ── Rendu ─────────────────────────────────────────────────────────────
    var yaw = 0, tilt = 0, goalYaw = 0, goalTilt = 0, ready = false, raf = 0;
    function size() {
      var r = frame.getBoundingClientRect(), dpr = Math.min(2, window.devicePixelRatio || 1);
      var w = Math.round(r.width * dpr), h = Math.round(r.height * dpr);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h);
    }
    function draw() {
      raf = 0;
      if (stopped || gl.isContextLost()) { fallback(); return; }
      yaw += (goalYaw - yaw) * 0.12; tilt += (goalTilt - tilt) * 0.12;
      var M = mul(PV, world(yaw, tilt));
      size();
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniformMatrix4fv(uM, false, new Float32Array(mul(CROP, M)));
      gl.drawElements(gl.TRIANGLES, idx.length, gl.UNSIGNED_SHORT, 0);
      overlay(M);
      if (!ready) { ready = true; frame.classList.add("is-3d"); }
      if (Math.abs(goalYaw - yaw) > 0.0004 || Math.abs(goalTilt - tilt) > 0.0004) raf = requestAnimationFrame(draw);
    }
    function onScroll() {
      if (stopped) return;
      var r = frame.getBoundingClientRect(), vh = window.innerHeight || 1;
      // -1 quand le plan entre par le bas, 0 au centre de l'écran, +1 quand il sort par le haut.
      var p = Math.max(-1, Math.min(1, ((vh / 2) - (r.top + r.height / 2)) / ((vh + r.height) / 2)));
      goalYaw = p * 0.12; goalTilt = -p * 0.05;
      if (!raf) raf = requestAnimationFrame(draw);
    }
    var image = new Image();
    image.onload = function () {
      if (stopped || gl.isContextLost()) { fallback(); return; }
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
      frame.insertBefore(canvas, svg);
      window.addEventListener("scroll", onScroll, { passive: true });
      window.addEventListener("resize", onScroll);
      onScroll();
    };
    image.src = img.currentSrc || img.src;
    window.trailMap3d = { set: function (p) { if (stopped) return; goalYaw = p * 0.12; goalTilt = -p * 0.05; if (!raf) raf = requestAnimationFrame(draw); } };
  }

  document.querySelectorAll(".trail-map-frame").forEach(function (frame) {
    try { start(frame); } catch (e) { /* le plan fixe reste affiché */ }
  });
})();
