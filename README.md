<div align="center">

<a href="https://www.dllusion.com">
  <img src="assets/dllusion-hero.svg" alt="FinancialTracker FiT by Studio DLLusion" width="100%" />
</a>

<br /><br />

<a href="https://www.dllusion.com"><img src="assets/nav-website.svg" alt="Studio DLLusion Website" height="34" /></a>&nbsp;
<a href="https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg"><img src="assets/nav-youtube.svg" alt="YouTube .keng" height="34" /></a>&nbsp;
<a href="#download"><img src="assets/nav-download.svg" alt="Download Windows Setup" height="34" /></a>&nbsp;
<a href="#architecture"><img src="assets/nav-architecture.svg" alt="Architecture" height="34" /></a>&nbsp;
<a href="#security"><img src="assets/nav-security.svg" alt="Security" height="34" /></a>&nbsp;
<a href="#build"><img src="assets/nav-build.svg" alt="Build From Source" height="34" /></a>&nbsp;
<a href="LICENSE"><img src="assets/nav-license.svg" alt="PolyForm Noncommercial 1.0.0" height="34" /></a>

<br /><br />

<a href="https://www.dllusion.com">
  <img src="assets/dllusion-badge.svg" alt="Studio DLLusion www.dllusion.com .keng" height="32" />
</a>

</div>

<br />

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

# FinancialTracker · FiT

Built solo by **.keng** at **[Studio DLLusion](https://www.dllusion.com)** (`www.dllusion.com`). Free for everyone, never for sale or corporate profit.

> **Your money is your business. Not theirs.**

**FinancialTracker (FiT)** is an offline budget, subscription, contract, and debt tracker for Windows. No bank logins, no cloud servers, no telemetry, and no paywalls. Every figure stays encrypted on your own PC.

<br />

<img src="assets/dllusion-bento.svg" alt="FinancialTracker FiT Overview" width="100%" />

<br />

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

<a id="download"></a>

## Download for Windows

Grab the Windows installer directly from this repository and run it:

* **[Download FiTSetup.exe](https://github.com/OfficialDLLusion/FinancialTracker/raw/main/FiTSetup.exe)** (`4.04 MB` · [`FiTSetup.exe`](FiTSetup.exe))
* **System**: Windows 10 or Windows 11 (64 bit) with WebView2 Runtime (preinstalled on Windows 11 and current Windows 10).
* **Easy Install**: Installs cleanly with Start Menu shortcut and Windows Uninstaller. Your encrypted vault in `%LOCALAPPDATA%\FiT` stays safe during updates.
* **SmartScreen Tip**: This is a free community release without a paid corporate certificate. If Windows shows a prompt, click **More info** and **Run anyway**, or verify the SHA256 hash below.
* **SHA256**: `08408A27D4FF64416CEC4D88FDE4D2947BA8FB273A12E63ACD8E0533AACB4EED`

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/simple-overview.png" alt="FiT Payday Ledger Workspace" width="100%" /><br />
      <sub><strong>Payday Ledger</strong> · Daily budget allowance, recurring bills, single expenses, and live totals</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/contracts-workbench.png" alt="Contracts and Cancellation Deadlines" width="100%" /><br />
      <sub><strong>Contracts Workbench</strong> · Notice period reminders, detected bills, and ready cancellation letters</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/settings-themes.png" alt="Visual Designs, Themes, and Languages" width="100%" /><br />
      <sub><strong>5 Visual Designs &amp; 46 Languages</strong> · Switch between Studio, Console, Glass, Flow, Vault, and gradients</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/unlock-screen.png" alt="Encrypted Local Vault" width="100%" /><br />
      <sub><strong>Encrypted Local Vault</strong> · PIN protected SQLCipher storage and encrypted backup restore</sub>
    </td>
  </tr>
</table>

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

## What Is Inside

* **Payday Cycles**: Runs from salary day to salary day and shows what remains per day until your next paycheck, without rewriting past months when prices change.
* **Spreadsheet Workspace**: Fast inline entry for single expenses, monthly or yearly subscriptions, and installment debts with live totals.
* **Contracts & Cancellation Letters**: Tracks notice deadlines, detects recurring contracts from your bills, and prepares cancellation letters ready to copy.
* **SEPA IBAN Guard**: Validates IBANs offline, keeps them masked on screen, blocks Windows clipboard history, and wipes copied IBANs after 20 seconds.
* **Encrypted Backups & EU CSV**: Saves encrypted `.fitbackup` snapshots across multiple folders or USB drives and exports semicolon separated EU CSV files.
* **5 Visual Designs & 46 Languages**: Five distinct workspace designs, solid and gradient themes, and 46 complete offline languages.

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

<a id="architecture"></a>

## Architecture

<img src="assets/dllusion-architecture.svg" alt="FinancialTracker FiT Architecture" width="100%" />

<br />

<a id="security"></a>

## Security Model

* **SQLCipher AES 256 + DPAPI**: Vault keys derive from your PIN via Argon2id and bind to your Windows user account via DPAPI inside a restricted NTFS folder.
* **Secondary Profile Symmetry**: Supports an optional second profile PIN while keeping symmetric database files on disk.
* **Privacy Veil & Offline CSP**: Hides numbers on window blur, locks via `Ctrl + L` or inactivity, shields against screen capture, and blocks all outbound network traffic.

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

<a id="build"></a>

## Build From Source

Requires **Windows 10 or 11 (x64)**, **Node.js 20+**, and **Rust (MSVC)**.

```bash
git clone https://github.com/OfficialDLLusion/FinancialTracker.git
cd FinancialTracker
npm ci
npm run check
cargo test
npm run tauri build
```

<img src="assets/dllusion-divider.svg" alt="" width="100%" />

## Credits & License

<table>
  <thead>
    <tr>
      <th align="left">Role</th>
      <th align="left">Name</th>
      <th align="left">Link</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><strong>Studio</strong></td>
      <td><strong>DLLusion</strong></td>
      <td><a href="https://www.dllusion.com">www.dllusion.com</a></td>
    </tr>
    <tr>
      <td><strong>Founder &amp; Developer</strong></td>
      <td><strong>.keng</strong></td>
      <td><a href="https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg">Official YouTube Channel</a></td>
    </tr>
    <tr>
      <td><strong>Repository</strong></td>
      <td><strong>OfficialDLLusion</strong></td>
      <td><a href="https://github.com/OfficialDLLusion/FinancialTracker">github.com/OfficialDLLusion/FinancialTracker</a></td>
    </tr>
  </tbody>
</table>

> **Required Notice:**
> `Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)`
>
> Every copy, fork, or derivative work must keep the studio name **DLLusion**, the website [www.dllusion.com](https://www.dllusion.com), the author **.keng**, and the [official YouTube channel](https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg) intact under [LICENSE](LICENSE) and [NOTICE](NOTICE).

* **Updates**: See [CHANGELOG.md](CHANGELOG.md).
* **Contributing**: See [CONTRIBUTING.md](CONTRIBUTING.md).
* **Note**: FiT is a local budgeting tool, not financial advice. Always keep your own `.fitbackup` copies.
* **License**: **PolyForm Noncommercial License 1.0.0**. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

<br />

<div align="center">
  <a href="https://www.dllusion.com">
    <img src="assets/dllusion-footer.svg" alt="The DLLusion Pledge" width="100%" />
  </a>
</div>
