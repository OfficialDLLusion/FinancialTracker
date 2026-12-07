# Contributing to FinancialTracker (FiT)

<p align="center">
  <a href="https://www.dllusion.com">
    <img src="assets/dllusion-badge.svg" alt="Studio DLLusion www.dllusion.com .keng" height="32" />
  </a>
</p>

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

**FinancialTracker (FiT)** is built by **.keng** at **[Studio DLLusion](https://www.dllusion.com)** (`www.dllusion.com`) as free noncommercial software. Pull requests that improve reliability, security, or translations are welcome.

## Ground Rules

1. **Offline Only**: Zero cloud calls, zero telemetry, and no weakening of the Tauri Content Security Policy.
2. **Tested Security & Math**: Back money math, cycle rollover, and SQLCipher changes with Rust tests.
3. **Keep Attribution Intact**: Never alter [LICENSE](LICENSE), [NOTICE](NOTICE), or the **DLLusion / .keng** header in source files.
4. **Noncommercial Sharing**: All contributions are shared under the PolyForm Noncommercial License 1.0.0.

## Pull Requests

1. Fork [OfficialDLLusion/FinancialTracker](https://github.com/OfficialDLLusion/FinancialTracker).
2. Run the local checks before opening a pull request:
   ```bash
   npm run check
   node scripts/verify-i18n.mjs
   cargo test
   ```
3. Never commit `target/`, `node_modules/`, `dist/`, or personal vault files.

## Bug Reports

* Share clear steps to reproduce, your Windows 10 or 11 version, and expected behavior.
* Never attach real `.fitbackup` snapshots, PINs, or private financial records to public issues.
