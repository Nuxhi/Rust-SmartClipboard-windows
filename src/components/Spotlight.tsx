import { useEffect, useRef, useState, type CSSProperties } from 'react';
import ParticleRays from './reactbits/ParticleRays';

// Le projecteur de l'onglet Performance. Il est préparé d'avance, pour
// s'allumer dès le clic.
// Sur grand écran, sa source est dans le coin en haut à droite de la page, et il
// vise tout seul le centre du carré, quelle que soit la taille de l'écran.
// Quand tout tient sur une colonne, il part du bord du carré.

// ─── Réglages ────────────────────────────────────────────────────────────────
const COLOR = '#ff5a36'; //       couleur de la lumière, celle des icônes
const OPACITY = 0.7; //           présence, de 0 (invisible) à 1
const INTENSITY = 0.6; //         force de la lumière
const RAY_COUNT = 9; //           nombre de rayons
const PARTICLE_COUNT = 6500; //   nombre de poussières
const SPEED = 1.3; //             vitesse du mouvement
const SPARKLE = 1.3; //           scintillement sous la souris

// Grand écran
const REACH = 2.2; //             portée : 1 = s'arrête au centre du carré
const FAN = 2; //                 ouverture de l'éventail de rayons
const TURN = 0; //                décale la visée, en degrés
const START_AT = 5; //            s'allume quand sa source arrive à ce % du haut de l'écran

// Téléphone et fenêtre étroite
const PHONE_FROM_BOTTOM = true; // true : de bas en haut ; false : de haut en bas
const PHONE_ANGLE = -34; //       direction sur téléphone
const TABLET_ANGLE = -50; //      direction entre 600 et 900 px de large
// ─────────────────────────────────────────────────────────────────────────────

const NARROW = { angle: PHONE_ANGLE, originX: 0.75, length: 1.75, spread: 1.3, flip: PHONE_FROM_BOTTOM, edge: 90, wide: false };

/** La direction et la taille du faisceau, pour la mise en page actuelle. */
function aim(light: HTMLElement) {
  if (window.innerWidth <= 600) return NARROW;
  if (window.innerWidth <= 900) return { ...NARROW, angle: TABLET_ANGLE };
  const box = light.getBoundingClientRect();
  const target = light.parentElement!.getBoundingClientRect();
  const dx = box.right - (target.left + target.width / 2);
  const dy = target.top + target.height / 2 - box.top;
  const distance = Math.hypot(dx, dy);
  // L'effet compte en hauteurs de canvas, et resserre sa largeur s'il est étroit.
  const unit = box.height * Math.min(1, Math.max(0.46, box.width / box.height));
  const angle = (-Math.atan2(dx, dy) * 180) / Math.PI + TURN;
  return {
    angle,
    originX: 1,
    length: (REACH * distance) / box.height,
    spread: (FAN * distance) / unit,
    flip: false,
    // Le bord haut de l'éventail, compté depuis la verticale : la lumière s'y éteint.
    edge: Math.min(88, Math.round(40 - angle)),
    wide: true,
  };
}

export default function Spotlight({ selected }: { selected: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const [beam, setBeam] = useState(NARROW);
  // Sur grand écran, la source dépasse sur l'accueil : on attend qu'il soit passé.
  const [arrived, setArrived] = useState(false);
  const on = selected && (arrived || !beam.wide);

  useEffect(() => {
    const light = ref.current!;
    const observer = new ResizeObserver(() => setBeam(aim(light)));
    observer.observe(light);
    observer.observe(light.parentElement!);
    const arrival = new IntersectionObserver(([entry]) => setArrived(entry.isIntersecting), {
      rootMargin: `0px 0px -${100 - START_AT}% 0px`,
    });
    arrival.observe(light);
    return () => {
      observer.disconnect();
      arrival.disconnect();
    };
  }, []);

  return (
    <div
      className="ft-light"
      ref={ref}
      data-on={on || undefined}
      data-flip={beam.flip || undefined}
      data-own-cursor={on ? beam.edge : undefined}
      style={{ '--edge': `${beam.edge}deg`, '--light': OPACITY } as CSSProperties}
      aria-hidden="true"
    >
      <ParticleRays
        active={on}
        color={COLOR}
        intensity={INTENSITY}
        angle={beam.angle}
        originX={beam.originX}
        spread={beam.spread}
        length={beam.length}
        flipY={beam.flip}
        rayCount={RAY_COUNT}
        particleCount={PARTICLE_COUNT}
        speed={SPEED}
        sparkle={SPARKLE}
      />
    </div>
  );
}
