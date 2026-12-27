[← BatteryHub](../README.md)

# Create your own language

BatteryHub comes in 23 languages (the files are in [`lang/`](../lang)). If yours is missing, or a translation is wrong, you can write your own in a few minutes, with no programming:

1. Right-click BatteryHub → *Settings* → *System* → *Language* → **Create your own language...**. A file `my-language.txt` is written to `%LOCALAPPDATA%\BatteryHub\Languages` and opens in Notepad. It lists every text of BatteryHub, one per line:

   ```
   @code = custom
   @name = My language
   @decimal = .

   Battery history = Battery history
   Charging = Charging
   {name}: battery at {level}% = {name}: battery at {level}%
   ```

2. Set **`@code`** to the language's code (e.g. `eo`, `ro`, `pt-PT`), **`@name`** to its own name (e.g. `Română`), as it should appear in the menu, and **`@decimal`** to its decimal separator: `.` (3.9 %/h) or `,` (3,9 %/h).
3. Translate the text **after** each `=`; leave the English text before it as it is. Keep `{placeholders}` such as `{name}` or `{level}` and `\n` (a line break) unchanged. A line left empty, or removed, shows the English text.
4. Save the file (UTF-8, Notepad's default), go to *Settings* → *System* → *Language* and pick your language. To see a change, pick it again.

**Fixing a built-in translation:** give the file the code of that language (e.g. `@code = pl`) and keep only the lines you want to change; they replace the built-in ones, everything else stays.

*Open the languages folder* in the same menu shows the folder with your files. They stay there across updates.

## Share your language

A finished or improved language can become part of BatteryHub for everyone:

- **As an issue (no Git needed):** open a [**new issue**](https://github.com/ferloom/Wireless-Device-Battery-Monitor/issues/new) titled e.g. *Language: Română*, attach your `.txt` file (drag it into the text box) and write which language it is, so it can be added in a next version.
- **As a pull request:** add the file to [`lang/`](../lang) as `<code>.txt` (e.g. `lang/ro.txt`) and add it to the list of built-in languages in [`src/i18n.rs`](../src/i18n.rs). `cargo test` checks that the file contains every text and keeps all placeholders.
