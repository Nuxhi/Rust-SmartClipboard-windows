import { useEffect, useState } from 'react';
import FaultyTerminal from './reactbits/FaultyTerminal';

const TERMINAL_SECONDS = 2.4; // le terminal met 2 s à s'allumer
const MAX_SECONDS = 6;
const EXIT_SECONDS = 0.6;

const wait = (seconds: number) => new Promise<void>(done => setTimeout(done, seconds * 1000));

/**
 * Attend que le terminal ait été affiché assez longtemps. On compte les images
 * comme lui (une image lente vaut 50 ms au plus) : sur un PC lent à démarrer,
 * il a ainsi le temps de s'allumer.
 */
const terminalLit = () =>
  new Promise<void>(done => {
    let shown = 0;
    let last = 0;
    const frame = (now: number) => {
      if (last) shown += Math.min(0.05, (now - last) / 1000);
      last = now;
      if (shown >= TERMINAL_SECONDS) done();
      else requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  });

/**
 * L'écran de chargement. L'attribut `data-loading` est posé sur <html> par le
 * script de Layout.astro ; le retirer dévoile la page, pendant que l'écran
 * s'éteint comme un vieux téléviseur.
 */
export default function Loader() {
  const [stage, setStage] = useState<'on' | 'leaving' | 'gone'>('on');

  useEffect(() => {
    const root = document.documentElement;
    if (!('loading' in root.dataset)) {
      setStage('gone');
      return;
    }
    let alive = true;
    (async () => {
      await Promise.race([Promise.all([terminalLit(), document.fonts.ready]), wait(MAX_SECONDS)]);
      if (!alive) return;
      setStage('leaving');
      delete root.dataset.loading;
      await wait(EXIT_SECONDS);
      if (alive) setStage('gone');
    })();
    return () => {
      alive = false;
    };
  }, []);

  if (stage === 'gone') return null;
  return (
    <div className="loader" data-leaving={stage === 'leaving' || undefined} role="status" aria-label="Chargement">
      <div className="loader-screen">
        <FaultyTerminal tint="#ff7a55" scale={1.4} curvature={0.2} brightness={0.9} mouseReact={false} clickEffect="none" />
      </div>
    </div>
  );
}
