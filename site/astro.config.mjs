import { defineConfig } from 'astro/config';

// GitHub Pages serves the project site at https://vnt87.github.io/etcherust/.
export default defineConfig({
  site: 'https://vnt87.github.io',
  base: '/etcherust',
  trailingSlash: 'always',
  output: 'static',
});
