import react from '@astrojs/react';
import { defineConfig } from 'astro/config';

// Pour GitHub Pages, ajouter ici :
//   site: 'https://nuxhi.github.io',
//   base: '/Rust-SmartClipboard-windows',
export default defineConfig({
  integrations: [react()],
  devToolbar: { enabled: false },
});
