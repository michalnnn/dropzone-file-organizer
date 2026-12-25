# Přispívání

Před změnou popište problém nebo zamýšlenou funkci v issue. U změn skenování přidejte testy pro prázdné složky, nepřístupné položky a přerušení. Operace měnící soubory musí mít náhled a výslovné potvrzení uživatele.

Před odesláním změn spusťte `pnpm build` a `cargo test --manifest-path src-tauri/Cargo.toml`. Změny rozhraní ověřte v desktopové aplikaci.
