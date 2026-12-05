import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { readFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

// T05: the sidebar is generated from lang_docs at build time by scripts/build-docs.js.
import { docsSidebar } from './src/config/sidebar';

// D2: the repo URL is read from Cargo.toml, never hand-copied twice.
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const cargoToml = readFileSync(resolve(REPO_ROOT, 'Cargo.toml'), 'utf8');
const repoMatch = cargoToml.match(/\[workspace\.package\][\s\S]*?\nrepository\s*=\s*"([^"]+)"/);
if (!repoMatch) throw new Error('astro.config.mjs: cannot read repository from Cargo.toml');
const repoUrl = repoMatch[1].replace(/\/+$/, '');

// T10 (D5): Fleen TextMate grammar generated from the lexer keyword table.
// Regenerate: npm run grammar (scripts/fleen-grammar.js). D9 assertion 4
// fails the build if the grammar keyword set drifts from token.rs.
const fleenGrammarPath = resolve(REPO_ROOT, 'website/src/grammars/fleen.tmLanguage.json');
let fleenGrammar;
try {
  fleenGrammar = JSON.parse(readFileSync(fleenGrammarPath, 'utf8'));
} catch (err) {
  throw new Error(
    `T10: cannot load Fleen grammar at ${fleenGrammarPath}: ${err.message}. Run \`npm run grammar\` (scripts/fleen-grammar.js).`,
  );
}

export default defineConfig({
  integrations: [
    starlight({
      title: 'Fleen',
      description: 'Documentation and resources for the Fleen language and toolchain.',
      // D3: /docs 为最新稳定版；旧版本 pinned 路由由后续卡片生成。
      sidebar: docsSidebar,
      // T08: Pagefind indexes built HTML in `astro:build:done` (Starlight built-in);
      // `pagefind/` is emitted under `dist/`. No search backend (PLAN D6).
      pagefind: true,
      // T10 (D5): Shiki/Fleen grammar — keyword set generated from lexer.
      expressiveCode: {
        shiki: {
          langs: [fleenGrammar],
        },
      },
      // T09: 首页样式。
      customCss: ['./src/styles/theme.css', './src/styles/home.css'],
      // T08: override Search to partition by version and default to latest.
      components: {
        Search: './src/components/Search.astro',
      },

      // D4: 英文无前缀（root），中文 /zh/；语言切换保留当前页面与版本。
      defaultLocale: 'root',
      locales: {
        root: {
          label: 'English',
          lang: 'en',
        },
        zh: {
          label: '简体中文',
          lang: 'zh-CN',
        },
      },

      editLink: {
        baseUrl: `${repoUrl}/edit/master/`,
      },
      social: [
        { icon: 'github', label: 'Fleen on GitHub', href: repoUrl },
      ],

    }),
  ],

  // Starlight 0.43 (Astro 5 content layer)：docs 集合由项目在 src/content.config.ts
  // 里用 docsLoader/docsSchema 注册（实测：去掉该注册后 0 个 docs 页构建并告警，
  // 故这里不能省），条目由 scripts/build-docs.js 在构建期生成（T05）。
  srcDir: './src',
  site: 'https://fleen-lang.github.io/',
});
