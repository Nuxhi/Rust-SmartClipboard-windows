import { useEffect, useRef, useState } from 'react';
import TechText from './reactbits/TechText';

const NAME = ['Rusty', 'Clipboard'];
const LINES = ['Copie 1, 2, 3.', 'Colle 1, 2, 3.'];

const ASSEMBLE_SECONDS = 1.6;
const NAME_SECONDS = 3.4; // assemblage compris
const LEAVE_SECONDS = 0.6;

type Stage = 'waiting' | 'name' | 'leaving' | 'done';

/**
 * Le titre de l'accueil : le nom de l'application s'assemble, reste quelques
 * secondes, puis laisse la place à l'accroche. Sans écran de chargement
 * (animations réduites, JavaScript coupé), l'accroche s'affiche directement.
 */
export default function HeroTitle() {
  const title = useRef<HTMLHeadingElement>(null);
  const [stage, setStage] = useState<Stage>('done');
  const [fontSize, setFontSize] = useState(100);

  useEffect(() => {
    const root = document.documentElement;
    if (!('loading' in root.dataset) || !title.current) return;
    const timers: number[] = [];
    setStage('waiting');
    setFontSize(parseFloat(getComputedStyle(title.current).fontSize));

    // L'écran de chargement retire `data-loading` quand il s'éteint.
    const observer = new MutationObserver(() => {
      if ('loading' in root.dataset) return;
      observer.disconnect();
      setStage('name');
      timers.push(
        window.setTimeout(() => setStage('leaving'), NAME_SECONDS * 1000),
        window.setTimeout(() => setStage('done'), (NAME_SECONDS + LEAVE_SECONDS) * 1000),
      );
    });
    observer.observe(root, { attributes: true, attributeFilter: ['data-loading'] });
    return () => {
      observer.disconnect();
      timers.forEach(clearTimeout);
    };
  }, []);

  return (
    <h1 ref={title} className="hero-title" data-stage={stage}>
      {LINES.map(line => <span key={line} className="hero-line">{line}</span>)}
      {(stage === 'name' || stage === 'leaving') && (
        <span className="hero-name" aria-hidden="true">
          {NAME.map(word => (
            <span key={word}>
              <TechText
                text={word}
                fontFamily='"Geist Variable", sans-serif'
                fontSize={fontSize}
                letterSpacing={-0.04}
                color="#f5f5f4"
                accentColor="#ff5a36"
                intro="assemble"
                introDuration={ASSEMBLE_SECONDS}
              />
            </span>
          ))}
        </span>
      )}
    </h1>
  );
}
