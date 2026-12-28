import { useEffect, useRef, type RefObject } from 'react';
import { clamp01, prefersReducedMotion } from './scroll';

// D'après « ASCII Field » de Cursor Lab (cursor-lab-ui.vercel.app).
// Ajouts : la grille couvre l'écran, elle s'efface caractère par caractère
// selon `strength`, un tracé automatique l'anime tant que rien ne bouge, et le
// haut de la page reste libre pour la barre de navigation.

// ─── Réglages ────────────────────────────────────────────────────────────────
const REACH = 115; //      taille de la tache autour du curseur, en px
const CELL = 14; //        taille d'un caractère, en px (plus petit = plus dense)
const LIFE = 1.4; //       durée de la traînée, en secondes
const INK = 1; //          vitesse à laquelle les caractères s'allument
const OPACITY = 0.8; //    luminosité, de 0 à 1
const RAMP = '_>'; //      caractères, du plus faible au plus fort
const TOP_SPACE = 80; //  zone vide en haut de la page, en px : le curseur n'y écrit pas
const TOP_FADE = 40; //    longueur du fondu juste en dessous, en px
// ─────────────────────────────────────────────────────────────────────────────

const AWAY = -1e4;

/** Un nombre stable entre 0 et 1 pour chaque case. */
const hash = (i: number) => ((Math.imul(i + 1, 2654435761) >>> 0) % 1000) / 1000;

export default function AsciiField({ strength }: { strength: RefObject<number> }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    const ctx = canvas?.getContext('2d');
    if (!canvas || !ctx || prefersReducedMotion()) return;

    let w = 0, h = 0, cols = 0, rows = 0;
    let heat = new Float32Array(0);
    let mx = AWAY, my = AWAY, lx = AWAY, ly = AWAY;
    let last = 0, clock = 0, raf = 0;
    let ghost = true; // personne n'a encore bougé la souris

    const fit = () => {
      const dpr = Math.min(devicePixelRatio, 2);
      w = window.innerWidth;
      h = window.innerHeight;
      canvas.width = w * dpr;
      canvas.height = h * dpr;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      cols = Math.ceil(w / CELL);
      rows = Math.ceil(h / CELL);
      heat = new Float32Array(cols * rows);
    };

    const stamp = (x: number, y: number, dose: number) => {
      const c0 = Math.max(0, Math.floor((x - REACH) / CELL));
      const c1 = Math.min(cols - 1, Math.floor((x + REACH) / CELL));
      const r0 = Math.max(0, Math.floor((y - REACH) / CELL));
      const r1 = Math.min(rows - 1, Math.floor((y + REACH) / CELL));
      for (let r = r0; r <= r1; r++) {
        for (let c = c0; c <= c1; c++) {
          const f = 1 - Math.hypot((c + 0.5) * CELL - x, (r + 0.5) * CELL - y) / REACH;
          if (f <= 0) continue;
          const i = r * cols + c;
          heat[i] = Math.min(1, heat[i] + f * f * dose);
        }
      }
    };

    const loop = (now: number) => {
      raf = 0;
      const visible = strength.current;
      const dt = last ? Math.min(0.05, (now - last) / 1000) : 0.016;
      last = now;
      ctx.clearRect(0, 0, w, h);
      if (visible <= 0 || document.hidden) {
        last = 0;
        heat.fill(0);
        return; // `wake` relance la boucle
      }

      if (ghost && !('loading' in document.documentElement.dataset)) {
        clock += dt;
        mx = w * (0.5 + 0.36 * Math.sin(clock * 0.9 - 1.2));
        my = h * (0.5 + 0.3 * Math.sin(clock * 1.37 + 0.6));
      }
      const top = TOP_SPACE - window.scrollY; // la limite défile avec la page
      const below = (y: number) => clamp01((y - top) / TOP_FADE); // 0 dans la zone vide

      if (mx > AWAY) {
        if (lx === AWAY) { lx = mx; ly = my; }
        const dose = INK * 0.55 * Math.min(2, dt * 60);
        // Suivre tout le segment parcouru, sinon un geste rapide laisse un trou.
        const steps = Math.max(1, Math.ceil(Math.hypot(mx - lx, my - ly) / (CELL * 0.7)));
        for (let i = 1; i <= steps; i++) {
          const y = ly + ((my - ly) * i) / steps;
          if (below(y) > 0) stamp(lx + ((mx - lx) * i) / steps, y, dose * below(y));
        }
        lx = mx;
        ly = my;
      }

      const fade = Math.pow(0.02, dt / LIFE);
      ctx.font = `${Math.round(CELL * 0.95)}px "Geist Mono Variable", ui-monospace, monospace`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillStyle = '#fff';
      for (let i = 0; i < heat.length; i++) {
        const v = (heat[i] *= fade);
        if (v < 0.05 || hash(i) >= visible) continue;
        const c = i % cols;
        const x = (c + 0.5) * CELL;
        const y = ((i - c) / cols + 0.5) * CELL;
        const open = below(y);
        if (open <= 0) continue;
        ctx.globalAlpha = v * OPACITY * open;
        ctx.fillText(
          RAMP[Math.min(RAMP.length - 1, Math.floor(v * RAMP.length))],
          x,
          y,
        );
      }
      raf = requestAnimationFrame(loop);
    };

    const wake = () => {
      if (!raf && strength.current > 0 && !document.hidden) raf = requestAnimationFrame(loop);
    };
    const move = (e: PointerEvent) => {
      if (e.pointerType === 'mouse' && ghost) {
        ghost = false;
        lx = ly = AWAY;
      }
      if (ghost) return;
      mx = e.clientX;
      my = e.clientY;
    };
    const leave = () => {
      if (!ghost) mx = my = lx = ly = AWAY;
    };

    fit();
    wake();
    window.addEventListener('resize', fit);
    window.addEventListener('scroll', wake, { passive: true });
    window.addEventListener('pointermove', move, { passive: true });
    document.documentElement.addEventListener('pointerleave', leave);
    document.addEventListener('visibilitychange', wake);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', fit);
      window.removeEventListener('scroll', wake);
      window.removeEventListener('pointermove', move);
      document.documentElement.removeEventListener('pointerleave', leave);
      document.removeEventListener('visibilitychange', wake);
    };
  }, [strength]);

  return <canvas ref={ref} className="ascii-field" aria-hidden="true" />;
}
