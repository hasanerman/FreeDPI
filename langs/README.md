# Website translations

Every file in this folder is one language of the [FreeDPI website](https://hasanerman.github.io/FreeDPI/). Adding or fixing a language only means editing a JSON file. You do not need to know HTML.

| File | Language |
| --- | --- |
| `en.json` | English (the source, every other file follows its structure) |
| `tr.json` | Türkçe |
| `ru.json` | Русский |
| `de.json` | Deutsch |
| `zh.json` | 简体中文 |
| `ar.json` | العربية |
| `fa.json` | فارسی |
| `vi.json` | Tiếng Việt |
| `ur.json` | اردو |

## Fix a translation

1. Open the language file on GitHub and click the pencil icon.
2. Change the text between the quotes. Keep the keys (the part before the `:`) as they are.
3. Click **Commit changes** and choose **Create a new branch and start a pull request**.

## Add a new language

1. Copy `en.json` to a new file named after the [language code](https://en.wikipedia.org/wiki/List_of_ISO_639_language_codes), for example `es.json` for Spanish or `fr.json` for French.
2. Set the first four fields:
   - `code`: the same code as the file name, for example `"es"`.
   - `name`: the name of the language in that language, for example `"Español"`. This appears in the language menu.
   - `locale`: the language and region, for example `"es_ES"`.
   - `appLang`: the app language used in the live demo. The app currently has `en`, `tr` and `ru`; use `"en"` if yours is not one of them.
3. Translate every other text. Keep the same keys and the same number of entries in each list. The FAQ list (`faq.items`) can have more or fewer questions.
4. Open a pull request. Mention the language in the title, for example "Add Spanish translation".

## Rules

- Only `hero.title` may contain HTML, and only `<br />` for a line break and `<span>...</span>` for the green highlighted words. Everything else is plain text.
- Keep `{version}` in `hero.metaWithVersion` exactly as it is. It is replaced with the latest version number.
- Product names stay as they are: FreeDPI, GoodbyeDPI, WinDivert, Discord, Windows, macOS, Linux.
- Please write naturally rather than word for word, and keep the tone short and friendly.
- Right-to-left languages (Arabic, Persian, Urdu, Hebrew, Pashto, Kurdish) are detected from the code and the page is mirrored automatically.
- Some translations were written without a native speaker. If yours reads unnaturally, a pull request that fixes it is very welcome.

## Preview locally

With Node.js installed, run this in the repository folder:

```
npm run site
```

It checks every language file, tells you exactly which field is missing or wrong, and writes the pages into `docs/`. Open `docs/<code>/index.html` in a browser to see your language. The maintainer runs the same command before publishing, so you do not have to commit the generated pages.

## Translating the app

The app itself (the window, tray menu and notifications) is translated in [`src/i18n.ts`](../src/i18n.ts) and [`src-tauri/src/i18n.rs`](../src-tauri/src/i18n.rs). Pull requests for new app languages are welcome too; copy the English block and translate it the same way.
