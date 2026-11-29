import { readFileSync, readdirSync, writeFileSync, mkdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const LANGS_DIR = join(ROOT, "langs");
const DOCS = join(ROOT, "docs");
const BASE = "https://hasanerman.github.io/FreeDPI/";
const DEFAULT = "en";
const APP_LANGS = ["en", "tr", "ru"];
const FREE_LENGTH = ["faq.items"];
const RTL = ["ar", "fa", "he", "ur", "ps", "ku"];

const ICONS = {
  power: '<path d="M12 3v8"/><path d="M6.4 6.6a8 8 0 1 0 11.2 0"/>',
  refresh: '<path d="M20 11a8 8 0 0 0-14.3-4.9L4 8"/><path d="M4 3v5h5"/><path d="M4 13a8 8 0 0 0 14.3 4.9L20 16"/><path d="M20 21v-5h-5"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18"/><path d="M12 3a14 14 0 0 0 0 18"/>',
  shield: '<path d="M12 3l7 3v6c0 4.5-3 7.8-7 9-4-1.2-7-4.5-7-9V6z"/><path d="M9 12l2 2 4-4"/>',
  pulse: '<path d="M3 12h4l2-6 4 12 2-6h6"/>',
  tray: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 14h5l1.5 2h5L16 14h5"/>',
  download: '<path d="M12 4v11"/><path d="M7 10l5 5 5-5"/><path d="M5 20h14"/>',
  windows: '<path d="M3 5.5l7.5-1v7H3zM12 4.3l9-1.3v8.5h-9zM3 12.5h7.5v7L3 18.5zM12 12.5h9V21l-9-1.3z" fill="currentColor" stroke="none"/>',
  apple: '<path d="M16.4 12.6c0-2.4 2-3.5 2.1-3.6-1.1-1.7-2.9-1.9-3.5-1.9-1.5-.2-2.9.9-3.7.9-.8 0-1.9-.9-3.2-.8-1.6 0-3.1 1-4 2.4-1.7 3-.4 7.4 1.2 9.8.8 1.2 1.8 2.5 3 2.4 1.2 0 1.7-.8 3.1-.8 1.5 0 1.9.8 3.2.8 1.3 0 2.2-1.2 3-2.4.9-1.4 1.3-2.7 1.3-2.8-.1 0-2.5-1-2.5-4zM14 5.6c.7-.8 1.1-1.9 1-3-1 0-2.1.7-2.8 1.5-.6.7-1.2 1.8-1 2.9 1.1.1 2.1-.6 2.8-1.4z" fill="currentColor" stroke="none"/>',
  linux: '<path d="M12 3c-2 0-3 1.7-3 4 0 1.5-.6 2.6-1.6 4C6.2 12.7 5 14.7 5 17c0 1.2.5 2 1.4 2.4.8.3 1.6.6 2.4 1.2.6.4 1.6.4 2.2 0h2c.6.4 1.6.4 2.2 0 .8-.6 1.6-.9 2.4-1.2.9-.4 1.4-1.2 1.4-2.4 0-2.3-1.2-4.3-2.4-6-1-1.4-1.6-2.5-1.6-4 0-2.3-1-4-3-4z"/><circle cx="10.5" cy="7.5" r=".6" fill="currentColor"/><circle cx="13.5" cy="7.5" r=".6" fill="currentColor"/>',
  github: '<path d="M12 2a10 10 0 0 0-3.2 19.5c.5.1.7-.2.7-.5v-1.7c-2.8.6-3.4-1.3-3.4-1.3-.4-1.2-1.1-1.5-1.1-1.5-.9-.6.1-.6.1-.6 1 .1 1.5 1 1.5 1 .9 1.5 2.4 1.1 3 .8.1-.6.4-1.1.6-1.3-2.2-.3-4.6-1.1-4.6-5 0-1.1.4-2 1-2.7-.1-.3-.4-1.3.1-2.7 0 0 .8-.3 2.8 1a9.6 9.6 0 0 1 5 0c1.9-1.3 2.8-1 2.8-1 .5 1.4.2 2.4.1 2.7.6.7 1 1.6 1 2.7 0 3.9-2.4 4.7-4.6 5 .4.3.7.9.7 1.9v2.8c0 .3.2.6.7.5A10 10 0 0 0 12 2z" fill="currentColor" stroke="none"/>',
  star: '<path d="M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.3-4.1 5.9-.9z" fill="currentColor" stroke="none"/>',
  languages: '<path d="M4 5h8"/><path d="M8 3v2"/><path d="M5.5 5c.8 3 3 5.5 6 7"/><path d="M10.5 5c-.6 3-2.8 6-6.5 8"/><path d="M13 21l4-9 4 9"/><path d="M14.3 18h5.4"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
};

const FEATURE_ICONS = ["power", "refresh", "globe", "shield", "pulse", "tray"];
const SHOTS = ["off", "connecting", "settings", "debug"];
const PLATFORMS = [
  ["windows", "Windows"],
  ["apple", "macOS"],
  ["linux", "Linux"],
];

const icon = (name, cls = "ic") => `<svg class="${cls}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;

const escape = (value) =>
  String(value).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const headline = (value) =>
  escape(value).replace(/&lt;br \/&gt;/g, "<br />").replace(/&lt;span&gt;/g, "<span>").replace(/&lt;\/span&gt;/g, "</span>");

const pathOf = (code) => (code === DEFAULT ? "" : `${code}/`);

function check(lang, base, trail = "") {
  for (const key of Object.keys(base)) {
    const where = trail ? `${trail}.${key}` : key;
    if (!(key in lang)) throw new Error(`missing "${where}"`);
    const expected = base[key];
    const actual = lang[key];
    if (Array.isArray(expected)) {
      if (!Array.isArray(actual) || actual.length === 0) throw new Error(`"${where}" must be a non-empty list`);
      if (!FREE_LENGTH.includes(where) && actual.length !== expected.length) {
        throw new Error(`"${where}" needs ${expected.length} entries, found ${actual.length}`);
      }
      if (expected[0] && typeof expected[0] === "object") actual.forEach((entry) => check(entry, expected[0], where));
    } else if (expected && typeof expected === "object") {
      check(actual, expected, where);
    } else if (typeof actual !== "string" || actual.trim() === "") {
      throw new Error(`"${where}" must be a non-empty text`);
    }
  }
}

function load() {
  const langs = readdirSync(LANGS_DIR)
    .filter((file) => file.endsWith(".json"))
    .sort()
    .map((file) => {
      const data = JSON.parse(readFileSync(join(LANGS_DIR, file), "utf8"));
      if (`${data.code}.json` !== file) throw new Error(`langs/${file}: "code" must be "${file.replace(".json", "")}"`);
      return data;
    });
  const base = langs.find((l) => l.code === DEFAULT);
  if (!base) throw new Error(`langs/${DEFAULT}.json is required`);
  for (const lang of langs) {
    try {
      check(lang, base);
    } catch (error) {
      throw new Error(`langs/${lang.code}.json: ${error.message}`);
    }
  }
  return [base, ...langs.filter((l) => l.code !== DEFAULT)];
}

function page(t, langs) {
  const code = t.code;
  const prefix = code === DEFAULT ? "" : "../";
  const url = BASE + pathOf(code);
  const appLang = APP_LANGS.includes(t.appLang) ? t.appLang : DEFAULT;
  const alternates = langs
    .map((l) => `  <link rel="alternate" hreflang="${l.code}" href="${BASE + pathOf(l.code)}" />`)
    .concat(`  <link rel="alternate" hreflang="x-default" href="${BASE}" />`)
    .join("\n");
  const json = (value) => JSON.stringify(value, null, 2).replace(/</g, "\\u003c");
  const appLd = json({
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: "FreeDPI",
    operatingSystem: "Windows 10, Windows 11, macOS 11+, Linux",
    applicationCategory: "UtilitiesApplication",
    description: t.ogDescription,
    url,
    downloadUrl: "https://github.com/hasanerman/FreeDPI/releases/latest",
    license: "https://www.gnu.org/licenses/gpl-3.0.html",
    author: { "@type": "Person", name: "hasanerman", url: "https://github.com/hasanerman" },
    offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
  });
  const faqLd = json({
    "@context": "https://schema.org",
    "@type": "FAQPage",
    mainEntity: t.faq.items.map((i) => ({ "@type": "Question", name: i.q, acceptedAnswer: { "@type": "Answer", text: i.a } })),
  });
  const langItems = langs
    .map(
      (l) =>
        `<a href="${prefix}${pathOf(l.code)}" hreflang="${l.code}" lang="${l.code}" data-lang="${l.code}"${l.code === code ? ' aria-current="true"' : ""}>${icon("check", "ic tick")}<span>${escape(l.name)}</span></a>`,
    )
    .join("");
  const features = t.features.items
    .map((f, i) => `<div class="feature"><span class="badge">${icon(FEATURE_ICONS[i])}</span><h3>${escape(f.title)}</h3><p>${escape(f.text)}</p></div>`)
    .join("");
  const steps = t.steps.items.map((s) => `<div class="step"><h3>${escape(s.title)}</h3><p>${escape(s.text)}</p></div>`).join("");
  const gallery = t.gallery.captions
    .map(
      (c, i) =>
        `<figure><img src="${prefix}screenshots/${SHOTS[i]}.png" width="380" height="600" loading="lazy" alt="FreeDPI: ${escape(c)}" /><figcaption>${escape(c)}</figcaption></figure>`,
    )
    .join("");
  const platforms = t.platforms.items
    .map(
      (text, i) =>
        `<div class="platform"><span class="badge">${icon(PLATFORMS[i][0])}</span><div><h3>${PLATFORMS[i][1]}</h3><p>${escape(text)}</p></div></div>`,
    )
    .join("");
  const faq = t.faq.items.map((i) => `<details><summary>${escape(i.q)}</summary><p>${escape(i.a)}</p></details>`).join("");
  const downloadFor = ["windows", "macos", "linux"].map((os) => `data-${os}="${escape(t.hero.downloadFor[os])}"`).join(" ");
  const supported = langs.map((l) => l.code).join(",");

  return `<!doctype html>
<html lang="${code}" dir="${RTL.includes(code) ? "rtl" : "ltr"}" data-page-lang="${code}" data-langs="${supported}">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${escape(t.title)}</title>
  <meta name="description" content="${escape(t.description)}" />
  <link rel="canonical" href="${url}" />
${alternates}
  <link rel="icon" type="image/png" href="${prefix}icon-32.png" />
  <link rel="stylesheet" href="${prefix}site.css" />
  <meta property="og:type" content="website" />
  <meta property="og:locale" content="${escape(t.locale)}" />
  <meta property="og:title" content="${escape(t.ogTitle)}" />
  <meta property="og:description" content="${escape(t.ogDescription)}" />
  <meta property="og:url" content="${url}" />
  <meta property="og:image" content="${BASE}social-preview.png" />
  <meta name="twitter:card" content="summary_large_image" />
  <script src="${prefix}lang.js"></script>
  <script type="application/ld+json">
${appLd}
  </script>
  <script type="application/ld+json">
${faqLd}
  </script>
</head>
<body>
  <header class="wrap nav">
    <a class="brand" href="${prefix}${pathOf(code)}"><img src="${prefix}icon.png" alt="" />FreeDPI</a>
    <nav class="nav-links">
      <a class="hide-mobile" href="#features">${escape(t.nav.features)}</a>
      <a class="hide-mobile" href="#faq">${escape(t.nav.faq)}</a>
      <details class="lang">
        <summary aria-label="${escape(t.nav.language)}">${icon("languages")}<span>${code.toUpperCase()}</span></summary>
        <div class="lang-menu">${langItems}</div>
      </details>
      <a class="pill" href="https://github.com/hasanerman/FreeDPI" aria-label="FreeDPI on GitHub">${icon("github")}<span class="hide-mobile">FreeDPI</span><span class="stars">${icon("star")}<span id="stars">0</span></span></a>
      <a class="author" href="https://github.com/hasanerman" title="hasanerman on GitHub"><img src="https://github.com/hasanerman.png?size=64" width="28" height="28" alt="hasanerman" /><span class="hide-mobile">hasanerman</span></a>
    </nav>
  </header>

  <main>
    <div class="wrap hero">
      <div>
        <h1>${headline(t.hero.title)}</h1>
        <p class="lead">${escape(t.hero.lead)}</p>
        <div class="actions">
          <a class="button primary" id="download" href="https://github.com/hasanerman/FreeDPI/releases/latest" ${downloadFor}>${icon("download")}<span>${escape(t.hero.download)}</span></a>
          <a class="button secondary" href="https://github.com/hasanerman/FreeDPI/releases/latest">${escape(t.hero.allDownloads)}</a>
        </div>
        <p class="meta" id="download-meta" data-template="${escape(t.hero.metaWithVersion)}">${escape(t.hero.meta)}</p>
      </div>
      <div class="demo-wrap">
        <div class="demo">
          <iframe src="${prefix}demo/index.html?lang=${appLang}" title="${escape(t.hero.demoTitle)}" width="380" height="600" loading="eager"></iframe>
        </div>
        <p class="demo-hint">${escape(t.hero.demoHint)}</p>
      </div>
    </div>

    <section id="features">
      <div class="wrap">
        <h2>${escape(t.features.title)}</h2>
        <p class="section-lead">${escape(t.features.lead)}</p>
        <div class="features">${features}</div>
      </div>
    </section>

    <section>
      <div class="wrap">
        <h2>${escape(t.steps.title)}</h2>
        <p class="section-lead">${escape(t.steps.lead)}</p>
        <div class="steps">${steps}</div>
      </div>
    </section>

    <section>
      <div class="wrap">
        <h2>${escape(t.gallery.title)}</h2>
        <p class="section-lead">${escape(t.gallery.lead)}</p>
        <div class="gallery">${gallery}</div>
      </div>
    </section>

    <section>
      <div class="wrap">
        <h2>${escape(t.platforms.title)}</h2>
        <div class="platforms">${platforms}</div>
        <p class="note">${escape(t.platforms.note)}</p>
      </div>
    </section>

    <section id="faq" class="faq">
      <div class="wrap">
        <h2>${escape(t.faq.title)}</h2>
        ${faq}
      </div>
    </section>
  </main>

  <footer>
    <div class="wrap footer">
      <div>
        <p>${escape(t.footer.disclaimer)}</p>
        <p><a href="https://github.com/hasanerman/FreeDPI">${escape(t.footer.source)}</a> · <a href="https://github.com/hasanerman/FreeDPI/blob/main/CHANGELOG.md">${escape(t.footer.changelog)}</a> · <a href="https://github.com/hasanerman/FreeDPI/issues">${escape(t.footer.report)}</a> · <a href="https://github.com/hasanerman/FreeDPI/tree/main/langs">${escape(t.footer.translate)}</a> · GPL-3.0</p>
      </div>
      <a class="author big" href="https://github.com/hasanerman"><img src="https://github.com/hasanerman.png?size=96" width="40" height="40" alt="" /><span><small>${escape(t.footer.madeBy)}</small>hasanerman</span></a>
    </div>
  </footer>
  <script src="${prefix}site.js" defer></script>
</body>
</html>
`;
}

function sitemap(langs) {
  const links = langs.map((l) => `    <xhtml:link rel="alternate" hreflang="${l.code}" href="${BASE + pathOf(l.code)}" />`).join("\n");
  const urls = langs.map((l) => `  <url>\n    <loc>${BASE + pathOf(l.code)}</loc>\n${links}\n  </url>`).join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${urls}\n</urlset>\n`;
}

const langs = load();
for (const lang of langs) {
  const dir = join(DOCS, pathOf(lang.code));
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "index.html"), page(lang, langs));
  console.log(`docs/${pathOf(lang.code)}index.html (${lang.name})`);
}
writeFileSync(join(DOCS, "sitemap.xml"), sitemap(langs));
console.log("docs/sitemap.xml");
