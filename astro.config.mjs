import react from '@astrojs/react';
import { defineConfig } from 'astro/config';

// L'adresse sur GitHub Pages est ajoutée à la publication, voir
// .github/workflows/pages.yml. Sur le PC, le site reste sur localhost:4321.
export default defineConfig({
  integrations: [react()],
  devToolbar: { enabled: false },
});
