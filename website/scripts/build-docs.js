// T06+T07 — 构建期：把 lang_docs/<每个版本>/{en,zh} 的 16 章 + README 生成为
// Starlight docs 集合。路由布局（slug→locale 由 slug 第一个路径段决定；文档一律放在
// docs/ 子目录下以匹配 PLAN D3/D4 的 /docs/... 路由）：
//
//   英文（root locale）：src/content/docs/docs/<版本>/*.md → /docs/<版本>/<章>
//                                 src/content/docs/docs/*.md        → /docs/<章>        （仅最新版，D3）
//   中文（zh locale）：  src/content/docs/zh/docs/<版本>/*.md → /zh/docs/<版本>/<章>
//                                 src/content/docs/zh/docs/*.md     → /zh/docs/<章>     （仅最新版）
//
// 旧版本页面注入 frontmatter（PLAN §8.1）：
//   banner： “你正在查看 0.0.9 版的文档，最新版为 0.0.11”（双语）
//   head：   <link rel="canonical" href="<最新版等价页面 /docs/... URL>">（SEO）
//
// 最新版同时出现在根路由（/docs/<章>）与 pinned 路由（/docs/<最新版>/<章>）。
//
// 零第三方依赖；缺章节、语种不一致、章节互链失效时立即退出非零（构建失败）。
// 只读 lang_docs，不改写文案（仅把章节互链改写成带版本前缀的 Starlight slug 路径）。
// 本脚本只清掉它自己生成的文件，绝不触碰 src/content/docs/ 下手写且已提交的页面。
//
// 断言（PLAN D9）：
//   (a) 生成的章节互链都指向真实存在的章节 slug（坏链即失败）；
//   (c) en / zh 章节数一致且逐章序号对齐；每个版本章节数 == CHAPTER_COUNT。
import { readdirSync, readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen 仓库根
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

import { VERSION_RE, semverDesc } from './lib/repo.js';
import { buildDecisions, parseDecisionMarker } from './decisions.js';
import { readRepoUrl as readRepoUrlShared } from './lib/repo.js';

const QUICKSTART_HEADING = { en: 'Running a Fleen program', zh: '运行 Fleen 程序' };
const CHAPTER_COUNT = 16;

function versionsIn(langDocsDir) {
  if (!existsSync(langDocsDir)) {
    throw new Error(`T06: lang_docs dir not found: ${langDocsDir}`);
  }
  const versions = readdirSync(langDocsDir).filter((d) => VERSION_RE.test(d));
  if (versions.length === 0) {
    throw new Error(`T06: no versions found under ${langDocsDir}`);
  }
  return versions.sort(semverDesc);
}

function readUtf8(path) {
  try {
    return readFileSync(path, 'utf8');
  } catch (err) {
    throw new Error(`T06: cannot read ${path}: ${err.code ?? err.message}`);
  }
}

function chapterFiles(dir) {
  return readdirSync(dir)
    .filter((f) => /^\d\d-.*\.md$/.test(f))
    .sort((a, b) => a.localeCompare(b));
}

// 章节标题取自 Markdown 一级标题。缺 H1 即失败，不静默回退成 “Untitled”。
function firstH1(md, source) {
  const m = md.match(/^#\s+(.+)/m);
  if (!m) throw new Error(`T06: ${source} has no H1 heading; cannot derive its sidebar title`);
  return m[1].trim();
}

// 把章节内部互链 "01-xxx.md" -> "/docs/<版本>/01-xxx"（Starlight slug 路径），保留锚点。
// 当 version 为空字符串时（最新版发布到根路由），目标为 "/docs/01-xxx"。
// 当 locale 为 'zh' 时，目标为 "/zh/docs/<版本>/<章>" 或 "/zh/docs/<章>"。
// slug→locale 由 slug 第一个路径段决定；文档放在 docs/ 子目录下，故 slug 为 docs/...
// 只改写链接目标，不改动任何文字内容（D2：读仓库 Markdown，不改写文案）。
function rewriteLinks(md, { version = '', locale = 'en' } = {}) {
  const prefix = (locale === 'zh' ? '/zh' : '') + '/docs' + (version ? `/${version}` : '');
  return md.replace(
    /]\((\d\d-[^)]*?)\.md(#.*)?\)/g,
    (_m, file, anchor = '') => `](${prefix}/${file}${anchor || ''})`,
  );
}

// T19 — 决策交叉链接：把语言参考里的 `<!-- decision: 0.0.7 D1 -->` 标记重写为指向
// docs/<版本>/PLAN.md 对应决策的 GitHub 锚点链接。标记是 HTML 注释，不进可见文案（D2：
// 读仓库 Markdown，不改写文字内容）；链接以 `↗ D<n>` 形式就地渲染。
// 目标不在注册表（版本无 PLAN / 决策号越界）即抛错（D9：坏链即构建失败）。
function rewriteDecisionMarkers(md, { decisions, source }) {
  if (!decisions) return md;
  const html = md.replace(/<!--[\s\S]*?-->/g, (comment) => {
    const parsed = parseDecisionMarker(comment);
    if (!parsed) return comment; // 普通注释，原样保留
    const links = [];
    for (const key of parsed.keys) {
      const dec = decisions.flat.get(key);
      if (!dec) {
        const [v, dn] = key.split(':'); // dn is already "D1"
        throw new Error(
          `T19: ${source} references unknown decision ${v} ${dn} — add it to docs/${v}/PLAN.md`,
        );
      }
      const url = `${decisions.repoUrl}/blob/master/docs/${dec.version}/PLAN.md#${dec.anchor}`;
      links.push(`[↗ D${dec.d}](${url})`);
    }
    return links.join(' ');
  });
  return html;
}

// D9(a)：改写后的互链必须指向真实生成的章节。返回失效目标列表（空 = 全部可解析）。
// files: [{ name, body }]；name 是内容根下的相对路径
//   例如 "docs/0.0.11/01-c.md"、"zh/docs/0.0.11/01-c.md"、"docs/01-c.md"。
export function brokenCrossLinks(files) {
  const norm = (s) => s.replace(/\/+$/, '') || '/';
  const slugs = new Set(files.map((f) => norm(`/${f.name.replace(/\.md$/, '')}`)));
  // 根路由 / docs 入口 / quickstart（最新版发布在 /docs/...）。
  for (const s of ['/', '/docs', '/zh', '/zh/docs', '/docs/quickstart', '/zh/docs/quickstart']) {
    slugs.add(norm(s));
  }
  const broken = [];
  // 匹配章节互链：可带 /zh 语种前缀，/docs 固定根，可带 /<版本>/，后跟章节号
  //   /docs/02-b            最新页
  //   /zh/docs/02-b         最新中文页
  //   /docs/0.0.11/02-b     版本页
  //   /zh/docs/0.0.11/02-b  版本中文页
  const linkRe = /\]\(((?:\/zh)?\/docs\/(?:\d+\.\d+\.\d+\/)?\d\d-[^)#]*)(#[^)]*)?\)/g;
  for (const { name, body } of files) {
    for (const [, target] of body.matchAll(linkRe)) {
      if (!slugs.has(norm(target))) broken.push(`${name} -> ${target}`);
    }
  }
  return broken;
}

// 从 README 抽取 quickstart 段落正文（不含该级标题本身）。缺失即返回 null。
export function extractQuickstart(readme, heading = QUICKSTART_HEADING.en) {
  const headingRe = /^##\s+(.+)$/gm;
  let start = -1;
  let m;
  while ((m = headingRe.exec(readme)) !== null) {
    if (m[1].trim() === heading) {
      start = m.index;
      break;
    }
  }
  if (start === -1) return null;
  const rest = readme.slice(start);
  const afterTitle = rest.indexOf('\n');
  const end = rest.indexOf('\n## ', afterTitle + 1);
  return (end === -1 ? rest.slice(afterTitle + 1) : rest.slice(afterTitle + 1, end)).trim();
}

function jsString(s) {
  return JSON.stringify(String(s));
}

function isGeneratedDocFile(name) {
  return name === 'index.md' || name === 'quickstart.md' || /^\d\d-.*\.md$/.test(name);
}

// 清理“上一轮生成的同名文件”，只删生成物本身；手写页面（introduction.md 等，已提交）
// 保持原样不受影响 —— 绝不整目录 rmSync。
// 清理范围：contentDir/docs/（en）、contentDir/zh/docs/（zh）下的生成文件与版本子目录，
// 以及 contentDir/zh/ 下的旧版生成文件（迁移兼容）。zh/ 目录本身不整体删除，避免误删
// 手写的 zh 页面（Standards Finding 3）。
function cleanGenerated(contentDir) {
  const cleanDir = (dir) => {
    if (!existsSync(dir)) return;
    for (const entry of readdirSync(dir)) {
      const full = join(dir, entry);
      if (isGeneratedDocFile(entry)) {
        rmSync(full, { force: true });
      } else if (VERSION_RE.test(entry)) {
        rmSync(full, { recursive: true, force: true });
      }
    }
  };

  // 迁移兼容：旧结构把生成文件放在 contentDir 根与 zh/ 根。
  cleanDir(contentDir);
  const zhDir = join(contentDir, 'zh');
  cleanDir(zhDir);

  // 新结构：生成文件放在 docs/ 子目录下。
  cleanDir(join(contentDir, 'docs'));
  cleanDir(join(zhDir, 'docs'));

  mkdirSync(join(contentDir, 'docs'), { recursive: true });
  mkdirSync(join(zhDir, 'docs'), { recursive: true });
}

// 旧版本横幅文本（PLAN §8.1）。
function bannerText(locale, version, latestVersion) {
  if (locale === 'zh') {
    return `你正在查看 ${version} 版的文档，最新版为 ${latestVersion}。`;
  }
  return `You are viewing documentation for version ${version}. The latest version is ${latestVersion}.`;
}

// T08: Pagefind version filter. Each indexed page gets a hidden filter value so
// search can partition by version and default to the latest (PLAN D6/T08).
function versionFilterSpan(version) {
  return `<span data-pagefind-filter="version" hidden>${version}</span>\n\n`;
}

// Write a page and record it in `files`. `frontMatter` excludes the `---` fences.
function emitPage(outPath, frontMatter, body, files, name) {
  writeFileSync(outPath, `---\n${frontMatter}\n---\n\n${body}\n`);
  files.push({ name, body });
}

// canonical <link> + optional `pagefind: false` front-matter suffix.
function canonicalHead(url, pagefindDisable = '') {
  return `\nhead: [{ tag: "link", attrs: { rel: "canonical", href: "${url}" } }]${pagefindDisable}`;
}

// Front-matter for versioned pages: old-version banner + canonical, canonical
// for latest-pinned copies (excluded from Pagefind), or just `pagefind:false`.
// `pagefindDisable` is `'\npagefind: false'` for pinned-latest, '' otherwise.
function versionedExtra(isOld, isLatest, canonical, pagefindDisable, banner) {
  if (isOld) {
    return `\nbanner: { content: ${jsString(banner)} }${canonicalHead(canonical, pagefindDisable)}`;
  }
  if (isLatest) return canonicalHead(canonical, pagefindDisable);
  return pagefindDisable;
}

// 最新版等价页面的 canonical URL（/docs/... 根路由，不带版本前缀，D3）。
function canonicalUrl(locale, chapterSlug) {
  const base = (locale === 'zh' ? '/zh' : '') + '/docs';
  const slug = chapterSlug ? chapterSlug.replace(/^\/+|\/+$/g, '') : '';
  const path = slug ? `${base}/${slug}/` : `${base}/`;
  return `https://fleen-lang.github.io${path.replace(/\/+/g, '/')}`;
}

const LOCALE_PREFIX = { en: '', zh: '/zh' };
const DOCS_BASE = '/docs';

function docsPath(locale, ...segments) {
  const seg = segments.filter(Boolean).join('/');
  return `${LOCALE_PREFIX[locale]}${DOCS_BASE}/${seg ? `${seg}/` : ''}`.replace(/\/+/g, '/');
}

function sidebarLink(...segments) {
  const seg = segments.filter(Boolean).join('/');
  return `${DOCS_BASE}/${seg ? seg : ''}`.replace(/\/+/g, '/');
}

// 为单个 (版本, 语种) 生成所有页面，返回 { files, items }。
function generateVersion(locale, versionDir, outDir, version, latestVersion, isLatest, decisions) {
  const readme = readUtf8(join(versionDir, locale, 'README.md'));
  const title = firstH1(readme, `${locale}/README.md`);

  const isOld = version !== latestVersion;
  const localeDir = locale === 'zh' ? 'zh/' : '';

  const files = [];
  const items = []; // { label, link, zhLabel }

  // README 作为文档首页（/docs/<版本>/ 或 /docs/）。
  const readmeLinked = rewriteDecisionMarkers(rewriteLinks(readme, { version, locale }), {
    decisions,
    source: `${locale}/README.md`,
  });
  // T08: pinned-latest duplicate is excluded from Pagefind (root-latest is indexed);
  // old-version pages carry a version filter for partitioned search.
  const pagefindDisable = isLatest ? '\npagefind: false' : '';
  const filterPrefix = isLatest ? '' : versionFilterSpan(version);
  const indexExtra = versionedExtra(
    isOld,
    isLatest,
    canonicalUrl(locale, ''),
    pagefindDisable,
    bannerText(locale, version, latestVersion),
  );
  const indexBody = `${filterPrefix}${readmeLinked}`;
  emitPage(
    join(outDir, 'index.md'),
    `title: ${jsString(title)}${indexExtra}`,
    indexBody,
    files,
    `${localeDir}docs/${version}/index.md`,
  );
  items.push({ label: 'Overview', link: isLatest ? DOCS_BASE : sidebarLink(version), zhLabel: '概览' });

  const chaps = chapterFiles(join(versionDir, locale));
  if (chaps.length !== CHAPTER_COUNT) {
    throw new Error(
      `T06: expected ${CHAPTER_COUNT} chapters for ${locale}/${version}, got ${chaps.length}`,
    );
  }

  for (let i = 0; i < chaps.length; i += 1) {
    const f = chaps[i];
    const md = readUtf8(join(versionDir, locale, f));
    const chapTitle = firstH1(md, f);
    const linked = rewriteDecisionMarkers(rewriteLinks(md, { version, locale }), {
      decisions,
      source: `${locale}/${f}`,
    });
    const chapSlug = f.replace(/\.md$/, '');
    const chapExtra = versionedExtra(
      isOld,
      isLatest,
      canonicalUrl(locale, chapSlug),
      pagefindDisable,
      bannerText(locale, version, latestVersion),
    );
    let body = linked;
    if (isOld) {
      const latestLink = docsPath(locale, chapSlug);
      body = `${linked}\n\n> [前往最新版 ${latestVersion} 同页](${latestLink}) | [Go to latest version ${latestVersion}](${latestLink})`;
    }
    body = `${filterPrefix}${body}`;
    emitPage(join(outDir, f), `title: ${jsString(chapTitle)}${chapExtra}`, body, files, `${localeDir}docs/${version}/${f}`);
    items.push({
      label: chapTitle,
      link: isLatest ? sidebarLink(chapSlug) : sidebarLink(version, chapSlug),
      zhLabel: locale === 'zh' ? chapTitle : '',
    });
  }

  // /docs/<版本>/quickstart
  const qs = extractQuickstart(readme, QUICKSTART_HEADING[locale]);
  if (!qs) {
    throw new Error(
      `T06: ${locale} README for ${version} has no '## ${QUICKSTART_HEADING[locale]}' section for /${version}/quickstart`,
    );
  }
  const qsExtra = versionedExtra(
    isOld,
    isLatest,
    canonicalUrl(locale, 'quickstart'),
    pagefindDisable,
    bannerText(locale, version, latestVersion),
  );
  let qsBody = qs;
  if (isOld) {
    const latestLink = docsPath(locale, 'quickstart');
    qsBody = `${qs}\n\n> [前往最新版 ${latestVersion} 同页](${latestLink}) | [Go to latest version ${latestVersion}](${latestLink})`;
  }
  qsBody = `${filterPrefix}${qsBody}`;
  emitPage(join(outDir, 'quickstart.md'), `title: Quick Start${qsExtra}`, qsBody, files, `${localeDir}docs/${version}/quickstart.md`);
  items.push({
    label: 'Quick Start',
    link: isLatest ? sidebarLink('quickstart') : sidebarLink(version, 'quickstart'),
    zhLabel: '快速开始',
  });

  // T14: 标准库参考（/docs/std，仅最新版渲染；旧版不单独生成 std 页）。
  if (isLatest) {
    items.push({
      label: 'Standard Library Reference',
      link: sidebarLink('std'),
      zhLabel: '标准库参考',
    });
  }

  return { files, items };
}

// 最新版同时发布到根路由（/docs/<章>、/zh/docs/<章>）。
// D3：/docs/<章> 自身 canonical 指向自己；根路由首页同理。
function publishLatestRoot(locale, versionDir, rootOutDir, latestVersion, decisions) {
  const readme = readUtf8(join(versionDir, locale, 'README.md'));
  const localeDir = locale === 'zh' ? 'zh/' : '';
  const files = [];
  // T08: root-latest pages are the indexed canonical copy for the latest version.
  const filterPrefix = versionFilterSpan(latestVersion);

  const readmeLinked = rewriteDecisionMarkers(rewriteLinks(readme, { locale }), {
    decisions,
    source: `${locale}/README.md (root)`,
  });
  const indexBody = `${filterPrefix}${readmeLinked}`;
  emitPage(
    join(rootOutDir, 'index.md'),
    `title: ${jsString(firstH1(readme, `${locale}/README.md`))}${canonicalHead(canonicalUrl(locale, ''))}`,
    indexBody,
    files,
    `${localeDir}docs/index.md`,
  );

  const chaps = chapterFiles(join(versionDir, locale));
  if (chaps.length !== CHAPTER_COUNT) {
    throw new Error(
      `T06: expected ${CHAPTER_COUNT} chapters for ${locale}/${versionDir}, got ${chaps.length}`,
    );
  }
  for (let i = 0; i < chaps.length; i += 1) {
    const f = chaps[i];
    const md = readUtf8(join(versionDir, locale, f));
    const chapLinked = rewriteDecisionMarkers(rewriteLinks(md, { locale }), {
      decisions,
      source: `${locale}/${f} (root)`,
    });
    const chapSlug = f.replace(/\.md$/, '');
    const chapBody = `${filterPrefix}${chapLinked}`;
    emitPage(
      join(rootOutDir, f),
      `title: ${jsString(firstH1(md, f))}${canonicalHead(canonicalUrl(locale, chapSlug))}`,
      chapBody,
      files,
      `${localeDir}docs/${f}`,
    );
  }

  const qs = extractQuickstart(readme, QUICKSTART_HEADING[locale]);
  if (!qs) {
    throw new Error(`T06: ${locale} README lacks quickstart section`);
  }
  const qsBlurb =
    locale === 'zh'
      ? `本文是[完整参考](${docsPath('zh')})的节选。完整的语言指南请见该页。`
      : `An excerpt of the [full reference](${docsPath('en')}). See that page for the complete guide.`;
  const qsBody = `${filterPrefix}${qsBlurb}\n\n${qs}`;
  emitPage(
    join(rootOutDir, 'quickstart.md'),
    `title: Quick Start${canonicalHead(canonicalUrl(locale, 'quickstart'))}`,
    qsBody,
    files,
    `${localeDir}docs/quickstart.md`,
  );

  return files;
}

function assertVersionChapters(versionDir, version) {
  for (const locale of ['en', 'zh']) {
    const dir = join(versionDir, locale);
    const chaps = chapterFiles(dir);
    const nums = chaps.map((f) => Number(f.slice(0, 2)));
    const expected = Array.from({ length: CHAPTER_COUNT }, (_, i) => i + 1);
    if (chaps.length !== CHAPTER_COUNT || nums.some((n, i) => n !== expected[i])) {
      throw new Error(
        `T06: ${locale}/${version} must contain chapters 01..${String(CHAPTER_COUNT).padStart(2, '0')}; got ${chaps.length} [${nums.join(',')}]`,
      );
    }
  }
  const enNums = chapterFiles(join(versionDir, 'en')).map((f) => Number(f.slice(0, 2)));
  const zhNums = chapterFiles(join(versionDir, 'zh')).map((f) => Number(f.slice(0, 2)));
  if (enNums.length !== zhNums.length || enNums.some((n, i) => n !== zhNums[i])) {
    throw new Error(
      `T06: ${version} en/zh chapter numbers misaligned: en=${enNums.join(',')} zh=${zhNums.join(',')}`,
    );
  }
}

// 主流程，返回统计供测试断言；不依赖 process.exit。
// paths 覆盖默认目录，供测试注入临时 lang_docs / 输出目录。
export function run(paths = {}) {
  const websiteDir = paths.websiteDir ?? WEBSITE_DIR;
  const langDocsDir = paths.langDocsDir ?? join(paths.root ?? ROOT, 'lang_docs');
  const contentDir = paths.contentDir ?? join(websiteDir, 'src', 'content', 'docs');
  const sidebarPath = paths.sidebarPath ?? join(websiteDir, 'src', 'config', 'sidebar.js');

  const versions = versionsIn(langDocsDir);
  const latestVersion = versions[0];

  // T19 — 决策交叉链接：构建期解析 docs/<版本>/PLAN.md 的决策标题表（D2 只读，
  // 不手抄决策标题；目标不存在即构建失败，D9）。
  const decisions = buildDecisions({ root: paths.root ?? ROOT });
  decisions.repoUrl = readRepoUrlShared(paths.root ?? ROOT, 'T19');

  cleanGenerated(contentDir);

  const allFiles = []; // { name, body } 用于 D9(a)
  const versionSidebar = {}; // version -> { en: items, zh: items }

  for (const version of versions) {
    const versionDir = join(langDocsDir, version);
    const isLatest = version === latestVersion;
    assertVersionChapters(versionDir, version); // D9(c) + T06: every version has 01..16 in both locales

    const enOut = join(contentDir, 'docs', version);
    const zhOut = join(contentDir, 'zh', 'docs', version);
    mkdirSync(enOut, { recursive: true });
    mkdirSync(zhOut, { recursive: true });

    const enResult = generateVersion('en', versionDir, enOut, version, latestVersion, isLatest, decisions);
    const zhResult = generateVersion('zh', versionDir, zhOut, version, latestVersion, isLatest, decisions);

    versionSidebar[version] = { en: enResult.items, zh: zhResult.items };
    allFiles.push(...enResult.files, ...zhResult.files);

    if (isLatest) {
      const enRootOut = join(contentDir, 'docs');
      const zhRootOut = join(contentDir, 'zh', 'docs');
      mkdirSync(enRootOut, { recursive: true });
      mkdirSync(zhRootOut, { recursive: true });
      allFiles.push(...publishLatestRoot('en', versionDir, enRootOut, latestVersion, decisions));
      allFiles.push(...publishLatestRoot('zh', versionDir, zhRootOut, latestVersion, decisions));
    }
  }

  // 生成侧栏配置：首个条目为“版本”分组（列出所有真实存在的版本），随后是最新版章节。
  const lines = [
    '// Auto-generated by scripts/build-docs.js (T06/T07). Do not edit by hand.',
    'export const docsSidebar = [',
  ];

  lines.push(`  { label: "Versions", translations: { zh: "版本" }, items: [`);
  for (let i = 0; i < versions.length; i += 1) {
    const v = versions[i];
    const last = i === versions.length - 1;
    lines.push(
      `    { label: ${jsString(v)}, link: ${jsString(sidebarLink(v))}, translations: { zh: ${jsString(v)} } }${last ? '' : ','}`,
    );
  }
  lines.push(`  ],},`);

  const latestItems = versionSidebar[latestVersion];
  const enItems = latestItems.en;
  const zhItems = latestItems.zh;
  for (let i = 0; i < enItems.length; i += 1) {
    const en = enItems[i];
    const zh = zhItems[i];
    lines.push(
      `  { label: ${jsString(en.label)}, link: ${jsString(en.link)}, translations: { zh: ${jsString(zh.zhLabel || en.label)} } },`,
    );
  }
  lines.push('];');

  mkdirSync(dirname(sidebarPath), { recursive: true });
  writeFileSync(sidebarPath, lines.join('\n') + '\n');

  // T08: expose latest version for Search component override (default-to-latest filter).
  const siteConfigPath = join(dirname(sidebarPath), 'site.js');
  writeFileSync(
    siteConfigPath,
    `// Auto-generated by scripts/build-docs.js (T08). Do not edit by hand.\nexport const LATEST_DOCS_VERSION = ${jsString(latestVersion)};\n`,
  );

  // D9(c) post-loop guard (actionable): latest sidebar must expose 16 chapters in both locales.
  const chapRe = /\d\d-/;
  const enSidebarChaps = enItems.filter((it) => chapRe.test(it.link));
  const zhSidebarChaps = zhItems.filter((it) => chapRe.test(it.link));
  const chapNum = (link) => Number(link.match(/\d\d/)?.[0]);
  if (
    enSidebarChaps.length !== CHAPTER_COUNT ||
    zhSidebarChaps.length !== CHAPTER_COUNT ||
    enSidebarChaps.some((e, i) => chapNum(e.link) !== chapNum(zhSidebarChaps[i].link))
  ) {
    throw new Error(
      `T06: latest ${latestVersion} sidebar chapter mismatch: en=${enSidebarChaps.length} [${enSidebarChaps.map((e) => chapNum(e.link)).join(',')}], zh=${zhSidebarChaps.length} [${zhSidebarChaps.map((e) => chapNum(e.link)).join(',')}]`,
    );
  }

  // D9(a)：章节互链必须都能解析到真实章节，否则构建失败。
  const broken = brokenCrossLinks(allFiles);
  if (broken.length > 0) {
    throw new Error(`T06: ${broken.length} broken chapter cross-link(s):\n  ${broken.join('\n  ')}`);
  }

  return {
    version: latestVersion,
    versions,
    chapters: CHAPTER_COUNT,
    sidebarEntries: enItems.length,
  };
}

// 仅在作为脚本直接执行时运行（测试通过 import { run } 复用，避免副作用）。
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { version, versions, chapters, sidebarEntries } = run();
  console.log(
    `T06 OK: latest=${version} (${versions.join(', ')}) — ${chapters} chapters, ${sidebarEntries} sidebar entries`,
  );
}
