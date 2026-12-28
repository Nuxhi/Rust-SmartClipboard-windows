import { useEffect, useRef, useState } from 'react';
import Search from 'reicon-react/icons/Search';

// De petites démonstrations à manipuler, avec des textes inventés.
// Elles ne lisent jamais le vrai presse-papiers du visiteur.

const HISTORY = [
  { day: 'Aujourd’hui', text: 'Réunion déplacée à jeudi, 10 h', from: 'Texte · Outlook', time: '14:05' },
  { day: 'Aujourd’hui', text: 'cargo build --release', from: 'Code · Terminal', time: '14:03' },
  { day: 'Aujourd’hui', text: 'https://slint.dev', from: 'Lien · Firefox', time: '14:02' },
  { day: 'Hier', text: '12 rue des Lilas, 69003 Lyon', from: 'Texte · Chrome', time: '18:47' },
  { day: 'Hier', text: 'Facture 2026-118', from: 'Texte · Excel', time: '11:20' },
];

const simplify = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

export function HistoryDemo() {
  const [query, setQuery] = useState('');
  const found = HISTORY.filter(item => simplify(item.text + item.from).includes(simplify(query.trim())));
  return (
    <div className="dm dm-history">
      <label className="dm-search">
        <Search size={18} />
        <input value={query} onChange={e => setQuery(e.target.value)} placeholder="Rechercher, par exemple « lyon »" aria-label="Rechercher dans l’historique d’exemple" spellCheck={false} />
      </label>
      <ul>
        {found.map((item, i) => (
          <li key={item.text}>
            {item.day !== found[i - 1]?.day && <h4>{item.day}</h4>}
            <div className="dm-row"><span>{item.text}<small>{item.from}</small></span><time>{item.time}</time></div>
          </li>
        ))}
      </ul>
      {found.length === 0 && <p className="dm-empty">Aucun résultat pour cette recherche.</p>}
    </div>
  );
}

// ─── Réglages ────────────────────────────────────────────────────────────────
// Si le visiteur ne fait rien, la démonstration avance toute seule.
// L'attente avant chaque exécution, en secondes : la 1re, la 2e, la 3e, la 4e.
// Après la dernière, le rythme repart du début.
const AUTO_DELAYS = [2, 2, 3, 5];
const AFTER_VISITOR = 5; //       l'attente quand le visiteur vient d'agir lui-même
const HIGHLIGHT_SECONDS = 1.5; // les touches brillent juste avant de s'enfoncer
// ─────────────────────────────────────────────────────────────────────────────

const SOURCES = ['Camille Martin', '12 rue des Lilas', '69003 Lyon'];

export function MultiCopyDemo() {
  // Deux compteurs suffisent : on copie dans l'ordre, on colle dans l'ordre.
  const [copied, setCopied] = useState(0);
  const [pasted, setPasted] = useState(0);
  const done = pasted === SOURCES.length;
  const demo = useRef<HTMLDivElement>(null);
  const [pressed, setPressed] = useState<'c' | 'v' | null>(null);
  const [autoRuns, setAutoRuns] = useState(0); // exécutions automatiques d'affilée, -1 : le visiteur a la main
  const [actions, setActions] = useState(0); // actions du visiteur
  const [onScreen, setOnScreen] = useState(false);
  const [highlight, setHighlight] = useState<'c' | 'v' | null>(null);

  const copy = () => {
    if (done) {
      // Recopier après la fin relance la démonstration.
      setCopied(1);
      setPasted(0);
    } else if (copied < SOURCES.length) {
      setCopied(copied + 1);
    }
  };
  const paste = () => {
    if (pasted < copied) setPasted(pasted + 1);
  };
  const restart = () => {
    setCopied(0);
    setPasted(0);
  };

  /** Une action du visiteur : on lui laisse la main un moment. */
  const byVisitor = (action: () => void) => {
    setAutoRuns(-1);
    setActions(actions + 1);
    action();
  };

  // Les vrais raccourcis du clavier, seulement quand la démonstration est à
  // l'écran. On réagit aux touches, sans lire ni modifier le presse-papiers.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      if (key !== 'c' && key !== 'v') return;
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.altKey || event.repeat) return;
      if ((event.target as Element).closest?.('input, textarea')) return;
      const box = demo.current?.getBoundingClientRect();
      if (!box?.height || box.bottom < 0 || box.top > window.innerHeight) return;
      setPressed(key);
      byVisitor(key === 'c' ? copy : paste);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  });

  // L'onglet est ouvert, au moins à moitié visible, et la page au premier plan.
  useEffect(() => {
    if (!demo.current) return;
    let inView = false;
    const update = () => setOnScreen(inView && !document.hidden);
    const observer = new IntersectionObserver(([entry]) => {
      inView = entry.intersectionRatio >= 0.5;
      update();
    }, { threshold: [0, 0.5] });
    observer.observe(demo.current);
    document.addEventListener('visibilitychange', update);
    return () => {
      observer.disconnect();
      document.removeEventListener('visibilitychange', update);
    };
  }, []);

  // Sans action du visiteur, on copie les textes restants, puis on les colle.
  useEffect(() => {
    if (!onScreen) setAutoRuns(0);
    if (!onScreen || done) return;
    const key = copied < SOURCES.length ? 'c' : 'v';
    const delay = autoRuns < 0 ? AFTER_VISITOR : AUTO_DELAYS[autoRuns % AUTO_DELAYS.length];
    const show = setTimeout(() => setHighlight(key), (delay - HIGHLIGHT_SECONDS) * 1000);
    const press = setTimeout(() => {
      setAutoRuns(autoRuns + 1);
      setPressed(key);
      if (key === 'c') copy();
      else paste();
    }, delay * 1000);
    return () => {
      clearTimeout(show);
      clearTimeout(press);
      setHighlight(null);
    };
  }, [onScreen, copied, pasted, autoRuns, actions]);

  // La touche dessinée s'enfonce un court instant.
  useEffect(() => {
    if (!pressed) return;
    const timer = setTimeout(() => setPressed(null), 140);
    return () => clearTimeout(timer);
  }, [pressed, copied, pasted]);

  return (
    <div className="dm dm-copy" ref={demo}>
      <div className="dm-cols">
        <div className="dm-doc">
          <h4>Tu copies</h4>
          {SOURCES.map((text, i) => (
            <p key={text} data-on={i < copied || undefined}>{text}<b>{i + 1}</b></p>
          ))}
        </div>
        <div className="dm-doc">
          <h4>Tu colles</h4>
          {SOURCES.map((text, i) => (
            <p key={text} data-on={i < pasted || undefined} data-empty={i >= pasted || undefined}>{i < pasted ? text : ' '}</p>
          ))}
        </div>
      </div>
      <div className="dm-keys">
        <button type="button" onClick={() => byVisitor(copy)} disabled={copied === SOURCES.length} data-pressed={pressed === 'c' || undefined} data-highlight={highlight === 'c' || undefined}><kbd>Ctrl</kbd><kbd>C</kbd></button>
        {done
          ? <button type="button" onClick={() => byVisitor(restart)}><kbd>Recommencer</kbd></button>
          : <button type="button" onClick={() => byVisitor(paste)} disabled={pasted === copied} data-pressed={pressed === 'v' || undefined} data-highlight={highlight === 'v' || undefined}><kbd>Ctrl</kbd><kbd>V</kbd></button>}
      </div>
      <p className="dm-hint" aria-live="polite">
        {done ? 'Trois copies, trois collages, un seul aller.'
          : copied === 0 ? 'Appuie sur Ctrl C pour commencer.'
          : `${copied - pasted} en attente.`}
      </p>
    </div>
  );
}

const ORDER = ['Prénom', 'Nom', 'Adresse', 'Téléphone'];

export function OrderDemo() {
  const [reversed, setReversed] = useState(false);
  return (
    <div className="dm dm-order">
      <div className="dm-switch" role="group" aria-label="Ordre de collage">
        <button type="button" aria-pressed={!reversed} onClick={() => setReversed(false)}>1 2 3</button>
        <button type="button" aria-pressed={reversed} onClick={() => setReversed(true)}>3 2 1</button>
      </div>
      <ul style={{ height: `${ORDER.length * 4}rem` }}>
        {ORDER.map((text, i) => {
          const place = reversed ? ORDER.length - 1 - i : i;
          return (
            <li key={text} data-next={place === 0 || undefined} style={{ transform: `translateY(${place * 4}rem)`, transitionDelay: `${place * 35}ms` }}>
              <b>{place + 1}</b>{text}<small>{place === 0 ? 'À coller ensuite' : `Copié en ${i + 1}`}</small>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export function PerformanceDemo() {
  return (
    <dl className="dm dm-perf">
      <div><dt>de mémoire privée, une fois la fenêtre fermée</dt><dd>2,5<small>Mo</small></dd></div>
      <div><dt>pour tout le programme, en un seul fichier</dt><dd>13,6<small>Mo</small></dd></div>
      <div><dt>requête réseau : rien ne quitte ton PC</dt><dd>0</dd></div>
    </dl>
  );
}
