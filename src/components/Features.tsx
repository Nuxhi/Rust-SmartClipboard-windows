import { useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import Copy from 'reicon-react/icons/Copy';
import History from 'reicon-react/icons/History';
import SortV from 'reicon-react/icons/SortV';
import Speedometer from 'reicon-react/icons/Speedometer';
import Spotlight from './Spotlight';
import { HistoryDemo, MultiCopyDemo, OrderDemo, PerformanceDemo } from './FeatureDemos';

type Feature = { id: string; icon: typeof Copy; title: string; text: ReactNode; Demo: () => ReactNode };

const FEATURES: Feature[] = [
  {
    id: 'historique',
    icon: History,
    title: 'Historique',
    text: 'Jusqu’à 1 000 textes, classés par jour et retrouvés en trois lettres. Chiffrés par Windows : seul ton compte peut les relire.',
    Demo: HistoryDemo,
  },
  {
    id: 'multi-copie',
    icon: Copy,
    title: 'Multi-copie',
    text: 'Copie tout ce qu’il te faut d’affilée. Chaque Ctrl V colle ensuite le texte suivant, sans aller-retour entre les fenêtres.',
    Demo: MultiCopyDemo,
  },
  {
    id: 'ordre',
    icon: SortV,
    title: 'Ordre de collage',
    text: 'Du premier copié au dernier, ou l’inverse. Un clic, et toute la file se retourne.',
    Demo: OrderDemo,
  },
  {
    id: 'performance',
    icon: Speedometer,
    title: 'Performance',
    text: 'Écrit en Rust, sans navigateur caché derrière. Fermer la fenêtre rend toute sa mémoire, et le clavier n’attend jamais l’affichage.',
    Demo: PerformanceDemo,
  },
];

const MOVES: Record<string, (i: number) => number> = {
  ArrowDown: i => (i + 1) % FEATURES.length,
  ArrowUp: i => (i + FEATURES.length - 1) % FEATURES.length,
  Home: () => 0,
  End: () => FEATURES.length - 1,
};

export default function Features() {
  const [active, setActive] = useState(0);
  const lit = FEATURES[active].id === 'performance';
  const tabs = useRef<(HTMLButtonElement | null)[]>([]);

  const onKeyDown = (event: KeyboardEvent) => {
    const move = MOVES[event.key];
    if (!move) return;
    event.preventDefault();
    const next = move(active);
    setActive(next);
    tabs.current[next]?.focus();
  };

  return (
    <div className="ft">
      <div className="ft-tabs" role="tablist" aria-label="Fonctionnalités" aria-orientation="vertical" onKeyDown={onKeyDown}>
        {FEATURES.map(({ id, icon: Icon, title, text }, i) => (
          <button
            key={id}
            id={`tab-${id}`}
            ref={el => { tabs.current[i] = el; }}
            role="tab"
            type="button"
            className="ft-tab"
            aria-selected={i === active}
            aria-controls={`panel-${id}`}
            tabIndex={i === active ? 0 : -1}
            onClick={() => setActive(i)}
          >
            <span className="ft-title"><Icon size={26} />{title}</span>
            <span className="ft-fold"><span><span className="ft-text">{text}</span></span></span>
          </button>
        ))}
      </div>
      <div className="ft-stage">
        <Spotlight selected={lit} />
        {FEATURES.map(({ id, Demo }, i) => (
          <div key={id} id={`panel-${id}`} role="tabpanel" aria-labelledby={`tab-${id}`} className="ft-panel" hidden={i !== active}>
            <Demo />
          </div>
        ))}
      </div>
    </div>
  );
}
