// Loads the game (reach_branch.wasm), sends it keys and draws its 80×25 grid on a canvas.
// Each character sits in its own cell, so symbols from fallback fonts never shift the columns.
(async () => {
  const W = 80, H = 25;
  const COLORS = ['#7d848c', '#c9cdd3', '#ffffff', '#c9a227', '#7fc98a', '#ef6b6b', '#8db4d9', '#ad8ce8'];
  const SEL_BG = '#24282e';
  const canvas = document.getElementById('screen');
  const ctx = canvas.getContext('2d');
  const FONT_PX = 16;
  const FONT = `${FONT_PX}px "Cascadia Mono", Consolas, "DejaVu Sans Mono", monospace`;

  const { instance } = await WebAssembly.instantiateStreaming(fetch('reach_branch.wasm'), {});
  const rb = instance.exports;
  const seed = Math.floor(Math.random() * 2 ** 32);
  rb.rb_start(seed >>> 0, Date.now() >>> 0);

  // The archive (findings kept between runs) and the run in progress live in this browser's storage.
  const SAVE = 'reach-branch-archive';
  try {
    const saved = new TextEncoder().encode(localStorage.getItem(SAVE) || '');
    if (saved.length) {
      const at = rb.rb_in_ptr(saved.length);
      new Uint8Array(rb.memory.buffer, at, saved.length).set(saved);
      rb.rb_load();
    }
  } catch { /* storage blocked: play without an archive */ }
  function saveArchive() {
    const len = rb.rb_save();
    if (!len) return;
    const text = new TextDecoder().decode(new Uint8Array(rb.memory.buffer, rb.rb_out_ptr(), len));
    try { localStorage.setItem(SAVE, text); } catch { /* same */ }
  }

  ctx.font = FONT;
  const cw = Math.ceil(ctx.measureText('M').width);
  const ch = Math.ceil(FONT_PX * 1.35);
  const dpr = window.devicePixelRatio || 1;
  canvas.width = W * cw * dpr;
  canvas.height = H * ch * dpr;
  canvas.style.width = `${W * cw}px`;
  ctx.scale(dpr, dpr);

  const decoder = new TextDecoder();
  function draw() {
    const len = rb.rb_render();
    const bytes = new Uint8Array(rb.memory.buffer, rb.rb_out_ptr(), len);
    const lines = decoder.decode(bytes).split('\n');
    ctx.fillStyle = '#0d0f12';
    ctx.fillRect(0, 0, W * cw, H * ch);
    ctx.font = FONT;
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'center';
    for (let y = 0; y < H; y++) {
      const text = Array.from(lines[y] || '');
      const style = lines[H + y] || '';
      for (let x = 0; x < W; x++) {
        const v = parseInt(style[x] || '1', 16);
        if (v >= 8) {
          ctx.fillStyle = SEL_BG;
          ctx.fillRect(x * cw, y * ch, cw, ch);
        }
        const c = text[x];
        if (!c || c === ' ') continue;
        ctx.fillStyle = COLORS[v & 7];
        ctx.fillText(c, x * cw + cw / 2, y * ch + ch / 2);
      }
    }
  }

  const KEYS = { ArrowUp: 1, ArrowDown: 2, ArrowLeft: 3, ArrowRight: 4, Tab: 9, Enter: 13, Escape: 27 };
  // While a shift plays out, advance the animation every 70 ms.
  let timer = null;
  function animate() {
    if (timer) return;
    timer = setInterval(() => {
      const running = rb.rb_tick();
      draw();
      if (!running) { clearInterval(timer); timer = null; }
    }, 70);
  }
  function send(code) {
    rb.rb_key(code);
    saveArchive();
    draw();
    animate();
  }
  canvas.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const code = KEYS[e.key] ?? (e.key.length === 1 ? e.key.toLowerCase().codePointAt(0) : null);
    if (code == null) return;
    e.preventDefault();
    send(code);
  });
  document.querySelectorAll('.pad button').forEach((b) => b.addEventListener('click', () => { send(Number(b.dataset.k)); canvas.focus(); }));
  // The main menu's camera monitor, unless the reader prefers less motion.
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    setInterval(() => { if (!timer && rb.rb_idle()) draw(); }, 400);
  }
  draw();
  canvas.focus();
})().catch((err) => {
  document.querySelector('main').insertAdjacentHTML('afterbegin', '<p class="hint">The game could not start in this browser.</p>');
  console.error(err);
});
