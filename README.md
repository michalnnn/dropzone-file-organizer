# DROPZONE

Lokální desktopový organizátor souborů postavený na Tauri 2, Reactu, TypeScriptu a Rustu. Pracovní název projektu je před veřejným vydáním potřeba znovu posoudit. Viz [konkurenční analýza](COMPETITION.md).

## Milník 1

- Tmavé a světlé rozhraní se sedmi navigačními sekcemi.
- Výběr složky a lokální rekurzivní analýza názvů, velikostí a času změny.
- Průběh a zastavení analýzy, statistiky, filtrování souborů a rozložení podle kategorií.
- Soubory se při analýze pouze čtou. Aplikace zatím neprovádí přesuny ani mazání.
- Ukázková data lze otevřít výslovně přes Explore sample. Jsou označená jako ukázka.
- Historie analýz je v tomto milníku dostupná během aktuální relace.

Rozhraní je v angličtině. Smart Cleanup, Duplicates a Automation mají zatím informační obrazovky. SQLite, potvrzování přesunů, historie změn a jejich vracení jsou plánované pro další milníky.

## Požadavky

Windows 10/11, Node.js s pnpm, Rust stable pro MSVC, Microsoft C++ Build Tools a WebView2. Podrobnosti jsou v [požadavcích Tauri](https://v2.tauri.app/start/prerequisites/). Linux je další cílová platforma a vyžaduje příslušné systémové balíčky Tauri.

## Spuštění

V adresáři projektu spusťte

```sh
pnpm install
pnpm desktop
```

Pro samostatnou kontrolu rozhraní použijte `pnpm dev` a otevřete adresu vypsanou Vite. Prohlížeč umožňuje zobrazit ukázku, skutečný výběr složky vyžaduje desktopovou aplikaci.

```sh
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
pnpm tauri build
```

Pro vývoj na tomto počítači byl Rust nainstalován do `.toolchain`. Pokud není dostupný v PATH, v PowerShellu z kořene projektu nastavte

```powershell
$env:CARGO_HOME = Join-Path (Get-Location) '.toolchain/cargo'
$env:RUSTUP_HOME = Join-Path (Get-Location) '.toolchain/rustup'
$env:Path = (Join-Path $env:CARGO_HOME 'bin') + ';' + $env:Path
```

## Soukromí a chování

Analýza čte metadata souborů ve vybrané složce. Symbolické odkazy se při procházení nenásledují. Nepřístupné položky se započítají mezi přeskočené. Aplikace nevyžaduje účet a neodesílá obsah souborů.

## Plán

1. Analýza vybrané složky a dashboard.
2. Skupiny duplicit podle velikosti a SHA-256.
3. Návrhy přesunů s náhledem, potvrzením a historií podporující vrácení.
4. Podrobnější mapa složek a pravidla organizace.
5. Testování na Windows a Linuxu, instalační balíčky a GitHub Releases.

## Licence

[MIT](LICENSE)
