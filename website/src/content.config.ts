// Starlight 0.43 (Astro 5 content layer): the project registers the `docs`
// collection itself; Starlight no longer injects it automatically.
// Docs entries are generated at build time by scripts/build-docs.js (T05-T07).
import { defineCollection } from 'astro:content';
import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';

export const collections = {
  docs: defineCollection({
    loader: docsLoader({
      // Astro's default generateId slugifies each segment with github-slugger,
      // which turns version dirs like "0.0.11" into "0011". Preserve dots so
      // /docs/0.0.11/... routes match PLAN D3/T06.
      generateId: ({ entry, data }) => {
        if (data.slug) return String(data.slug);
        return entry
          .replace(/\.[^.]+$/, '')
          .replace(/\\/g, '/')
          .replace(/\/index$/, '');
      },
    }),
    schema: docsSchema(),
  }),
};
