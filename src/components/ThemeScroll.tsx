import { useEffect, useRef, useState, type CSSProperties } from 'react';
import AppWindow, { type Clip } from './AppWindow';
import { clamp01, smooth } from './scroll';

// ─── Réglage ─────────────────────────────────────────────────────────────────
// La distance à défiler pour chaque étape, en % de la hauteur de l'écran.
// Plus petit = chaque coup de molette avance plus vite. (C'était 87 au départ.)
const SCROLL_PER_STEP = 65;
// ─────────────────────────────────────────────────────────────────────────────

// Un mot par étape. Les trois premiers en thème clair, les suivants en sombre.
const WORDS = ['Copie.', 'Copie.', 'Encore.', 'Colle.', 'Colle.', 'Suivant.'];

// La liste affichée à chaque étape : elle se remplit, puis se vide.
const QUEUE: [from: number, to: number][] = [[0, 3], [0, 4], [0, 5], [1, 5], [2, 5], [3, 5]];

const CLIPS: Clip[] = [
  { text: '12 rue des Lilas, 69003 Lyon', kind: 'Texte', source: 'Chrome', time: '14:02' },
  { text: 'https://slint.dev', kind: 'Lien', source: 'Firefox', time: '14:02' },
  { text: 'cargo build --release', kind: 'Code', source: 'Terminal', time: '14:03' },
  { text: 'Réunion déplacée à jeudi, 10 h', kind: 'Texte', source: 'Outlook', time: '14:05' },
  { text: '2026-118', kind: 'Nombre', source: 'Excel', time: '14:06' },
];

// Le défilement, de 0 à 6. Entre 2 et 4, le thème sombre recouvre le clair.
const LENGTH = 6;
const WIPE_START = 2;
const WIPE_END = 4;

/** La position dans la liste des mots, qui marque une pause sur chacun. */
const wordAt = (t: number) => {
  if (t < WIPE_START) return Math.floor(t) + smooth(((t % 1) - 0.3) / 0.6);
  if (t < WIPE_END) return 2 + smooth((t - WIPE_START - 0.6) / 0.8);
  const rest = Math.min(t - WIPE_END, 1.999);
  return 3 + Math.floor(rest) + smooth(((rest % 1) - 0.1) / 0.6);
};

export default function ThemeScroll() {
  const section = useRef<HTMLElement>(null);
  const [step, setStep] = useState(0);

  useEffect(() => {
    const el = section.current;
    if (!el) return;
    let raf = 0;
    const update = () => {
      raf = 0;
      const travel = el.offsetHeight - window.innerHeight;
      const t = clamp01(-el.getBoundingClientRect().top / travel) * LENGTH;
      const word = wordAt(t);
      const wipe = clamp01((t - WIPE_START) / (WIPE_END - WIPE_START));
      el.style.setProperty('--word', word.toFixed(4));
      el.style.setProperty('--wipe', wipe.toFixed(4));
      el.toggleAttribute('data-covered', wipe === 1);
      setStep(Math.round(word));
    };
    const onScroll = () => {
      raf ||= requestAnimationFrame(update);
    };
    update();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
    };
  }, []);

  const [from, to] = QUEUE[step];
  const layer = (theme: 'light' | 'dark') => (
    <div className="ts-layer" data-theme={theme}>
      <div className="ts-words">
        <div className="ts-reel">
          {WORDS.map((word, i) => <span key={i} data-active={i === step || undefined}>{word}</span>)}
        </div>
      </div>
      <div className="ts-window"><AppWindow theme={theme} clips={CLIPS} from={from} to={to} /></div>
      <p className="ts-label">{theme === 'light' ? 'Thème clair' : 'Thème sombre'}</p>
    </div>
  );

  return (
    <section id="themes" className="ts" ref={section} style={{ '--word': 0, '--wipe': 0, height: `${100 + LENGTH * SCROLL_PER_STEP}svh` } as CSSProperties}>
      <h2 className="sr-only">L’application en thème clair et en thème sombre</h2>
      <div className="ts-stage" aria-hidden="true">
        {layer('light')}
        {layer('dark')}
      </div>
    </section>
  );
}
