import { defineCollection, z } from 'astro:content';
import { glob } from 'astro/loaders';

// The documentation: markdown files in src/content/docs. `order` sets the sidebar order.
const docs = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/docs' }),
  schema: z.object({
    title: z.string(),
    order: z.number(),
    summary: z.string(),
  }),
});

export const collections = { docs };
