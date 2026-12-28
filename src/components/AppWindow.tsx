import type { ReactNode } from 'react';

// La fenêtre de l'application, redessinée d'après rustyFront/ui (palette
// « Neutre »). Tout est en `em` : elle se redimensionne avec son conteneur.

const paths = {
  logo: 'M9 4H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-3M9 4a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v2H9zM15 4h1a2 2 0 0 1 2 2v2M8 11h6m-6 4h4m4-3h6m-3-3 3 3-3 3',
  clipboard: 'M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3M9 3h6v4H9zM8 12h8m-8 5h5',
  history: 'M21 12a9 9 0 1 1-9-9 9 9 0 0 1 9 9Z M12 7v5l3 2',
  settings: 'M10 3h4l.6 2.5 2 .9 2.3-.9 2 3.5-1.7 1.8v2.4l1.7 1.8-2 3.5-2.3-.9-2 .9L14 21h-4l-.6-2.5-2-.9-2.3.9-2-3.5 1.7-1.8v-2.4L3.1 9l2-3.5 2.3.9 2-.9zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z',
  info: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM12 11v5M12 7.8v.2',
  arrow: 'M4 12h15m-6-6 6 6-6 6',
  chevron: 'm9 6 6 6-6 6',
  sort: 'M8 4v16m-4-4 4 4 4-4m4 4V4m-4 4 4-4 4 4',
  trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5m4-5v5',
  minus: 'M5 12h14',
  square: 'M5 5h14v14H5z',
  close: 'm6 6 12 12M18 6 6 18',
};

function Icon({ name, size = 16 }: { name: keyof typeof paths; size?: number }) {
  const em = `${size / 16}em`;
  return (
    <svg width={em} height={em} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round">
      <path d={paths[name]} />
    </svg>
  );
}

export type Clip = { text: string; kind: string; source: string; time: string };

type Props = {
  theme: 'light' | 'dark';
  clips: Clip[];
  /** Les textes visibles : de `from` (inclus) à `to` (exclu). */
  from: number;
  to: number;
};

const NavItem = ({ icon, children, active }: { icon: keyof typeof paths; children: ReactNode; active?: boolean }) => (
  <div className="aw-nav" data-active={active || undefined}>
    <Icon name={icon} />
    <span>{children}</span>
    {active && <Icon name="chevron" size={13} />}
  </div>
);

export default function AppWindow({ theme, clips, from, to }: Props) {
  const waiting = to - from;
  return (
    <div className="aw-frame">
      <div className="aw" data-theme={theme} aria-hidden="true">
        <div className="aw-side">
          <div className="aw-brand"><Icon name="logo" size={20} />rustyClipboard</div>
          <hr />
          <NavItem icon="clipboard" active>Presse-papier</NavItem>
          <NavItem icon="history">Historique</NavItem>
          <div className="aw-grow" />
          <NavItem icon="settings">Paramètres</NavItem>
          <hr />
          <div className="aw-about">
            <span className="aw-info"><Icon name="info" /></span>
            <span><b>À propos</b><small>Version 0.3.2</small></span>
            <Icon name="chevron" size={13} />
          </div>
        </div>
        <div className="aw-main">
          <div className="aw-controls"><Icon name="minus" size={14} /><Icon name="square" size={14} /><Icon name="close" size={14} /></div>
          <div className="aw-page">
            <div className="aw-head">
              <div>
                <div className="aw-title">Presse-papier</div>
                <div className="aw-muted">{waiting} éléments en attente</div>
              </div>
              <div className="aw-order">
                <Icon name="sort" size={15} />Ordre
                <span className="aw-switch"><i data-active>1 2 3</i><i>3 2 1</i></span>
              </div>
            </div>
            <div className="aw-eyebrow"><span>FILE DE COLLAGE</span><span>COPIÉ À</span></div>
            <div className="aw-list">
              {clips.map((clip, i) => {
                const place = i - from;
                const shown = i >= from && i < to;
                return (
                  <div className="aw-row" key={clip.text} data-shown={shown || undefined} data-next={place === 0 || undefined}>
                    <div>
                      <div className="aw-clip">
                        <span className="aw-num">{`0${Math.max(1, place + 1)}`}</span>
                        <span className="aw-text">
                          <span data-code={clip.kind === 'Code' || undefined}>{clip.text}</span>
                          <small>{clip.kind} · {clip.source}</small>
                        </span>
                        <span className="aw-next"><Icon name="arrow" size={13} />À coller ensuite</span>
                        <span className="aw-time">{clip.time}</span>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
            <div className="aw-foot"><span className="aw-clear"><Icon name="trash" size={17} />Vider la liste</span></div>
          </div>
        </div>
      </div>
    </div>
  );
}
