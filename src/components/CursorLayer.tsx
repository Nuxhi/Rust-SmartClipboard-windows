import { useEffect, useRef, useState } from 'react';
import AsciiField from './AsciiField';
import SwarmCursor from './reactbits/SwarmCursor';
import { clamp01, prefersReducedMotion } from './scroll';

// Le passage de relais, en part de la hauteur de l'accueil déjà défilée.
const HANDOVER_START = 0.12;
const HANDOVER_END = 0.6;

// L'essaim s'efface pendant que le pied de page monte : du bas de l'écran (1)
// jusqu'aux trois quarts. Le nom géant s'assemble ensuite sans être gêné.
const FOOTER_START = 1;
const FOOTER_END = 0.75;

/** Un élément qui a son propre effet est sous la souris, ou à l'écran au doigt. */
const isTaken = (mouse: { x: number; y: number }) => {
  const own = document.querySelector<HTMLElement>('[data-own-cursor]');
  if (!own) return false;
  const box = own.getBoundingClientRect();
  if (window.matchMedia('(hover: hover)').matches) {
    // La valeur de l'attribut : l'ouverture de l'éventail, depuis le coin en haut à droite.
    const angle = (Math.atan2(box.right - mouse.x, mouse.y - box.top) * 180) / Math.PI;
    return mouse.x > box.left && mouse.x < box.right && mouse.y > box.top && mouse.y < box.bottom && angle < Number(own.dataset.ownCursor);
  }
  return box.top < window.innerHeight * 0.8 && box.bottom > window.innerHeight * 0.2;
};

/**
 * Le curseur de tout le site. Sur l'accueil, il écrit des caractères ; en
 * descendant, ils s'effacent un à un pendant que les points de l'essaim
 * apparaissent au même endroit. L'essaim suit ensuite la souris, et disparaît
 * à l'arrivée du pied de page, qui a son propre effet. De même au-dessus d'un
 * élément marqué `data-own-cursor`, qui réagit déjà à la souris.
 */
export default function CursorLayer() {
  const ascii = useRef(1);
  const swarm = useRef(0);
  const [mode, setMode] = useState<'off' | 'mouse' | 'touch'>('off');

  useEffect(() => {
    if (prefersReducedMotion()) return;
    const footer = document.querySelector('.footer');
    const mouse = { x: -1, y: -1 };
    const update = () => {
      const scrolled = window.scrollY / window.innerHeight;
      const p = clamp01((scrolled - HANDOVER_START) / (HANDOVER_END - HANDOVER_START));
      ascii.current = 1 - p;
      const footerTop = footer ? footer.getBoundingClientRect().top / window.innerHeight : Infinity;
      const taken = isTaken(mouse);
      swarm.current = taken ? 0 : p * clamp01((footerTop - FOOTER_END) / (FOOTER_START - FOOTER_END));
    };
    const move = (event: PointerEvent) => {
      mouse.x = event.clientX;
      mouse.y = event.clientY;
      update();
    };
    update();
    // En phase de capture : les valeurs sont prêtes avant que les effets les lisent.
    window.addEventListener('scroll', update, { passive: true, capture: true });
    window.addEventListener('pointermove', move, { passive: true, capture: true });
    window.addEventListener('resize', update);
    // L'effet qui prend le relais s'allume ou s'éteint sans que la souris bouge.
    const takeover = new MutationObserver(update);
    takeover.observe(document.body, { subtree: true, attributeFilter: ['data-own-cursor'] });
    setMode(window.matchMedia('(hover: hover)').matches ? 'mouse' : 'touch');
    return () => {
      window.removeEventListener('scroll', update, { capture: true });
      window.removeEventListener('pointermove', move, { capture: true });
      window.removeEventListener('resize', update);
      takeover.disconnect();
    };
  }, []);

  if (mode === 'off') return null;
  return (
    <>
      <AsciiField strength={ascii} />
      <div className="swarm-layer" data-touch={mode === 'touch' || undefined} aria-hidden="true">
        <SwarmCursor
          size={1.4}
          speed={0}
          count={mode === 'touch' ? 200 : 470}
          spread={mode === 'touch' ? 50 : 90}
          gain={swarm}
          intro={false}
        />
      </div>
    </>
  );
}
