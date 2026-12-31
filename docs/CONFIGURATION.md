# Konfiguracja TOML

Nie musisz tworzyć konfiguracji: domyślne tryby i profile działają samodzielnie.
Plik i miejsce zapisu ustala aplikacja, nie Rust Common.

## Najprostszy przykład

```toml
[search]
mode = "smart"
limit = 1000

[filesystem]
skip_technical_dirs = true
include_technical_dirs = ["node_modules"]
```

## Dostępne ustawienia

| Klucz w [search] | Domyślne / wartości |
|---|---|
| profile | selector / files / directories / completion; wybiera host |
| mode | smart / exact / prefix / substring / terms / fuzzy / regex / typo |
| case | adaptive / sensitive / insensitive / smart (wielka litera wymusza ścisłe rozróżnianie) |
| sort | rank / natural / input |
| limit | 100 selector, 1000 pliki/katalogi, 20 completion; 1–10000 |
| quality | adaptive (Balanced) / broad / balanced / strict |
| strategy | auto / top-k |
| threads | 0 auto; 1 szeregowo; 2–8 limit pracowników |
| typo_max_edits | 2; 0–2 |
| ignore_diacritics | true / false |
| path_depth_weight | 4 katalogi, 1 pliki, 0 inne; 0–8 |

- Typowe ustawienia to mode, case i limit. Nie trzeba stroić quality ani threads.
- Wpisanie profile wybiera nowy zestaw domyślny przed nadpisaniami.
- `[completion] case = "adaptive"` — wyjątek dla profilu Completion.
- `[filesystem] include_technical_dirs = ["target", "node_modules"]` włącza wybrane pomijane nazwy.
- `[filesystem] skip_technical_dirs = false` włącza wszystkie techniczne katalogi, lecz nie magazyny poświadczeń.
- `[filesystem] excluded_dir_names` — opcjonalna kompletna lista dokładnych nazw zamiast domyślnej; nie wzorce glob.
- Nieznana opcja lub nieprawidłowa wartość daje błąd. Host nie powinien wtedy zastąpić poprawnej konfiguracji.
- Pełne przykłady: [search.toml](../examples/search.toml), [filesystem.toml](../examples/filesystem.toml).

## Wiele aplikacji

Używają tych samych nazw parametrów bibliotecznych, ale mogą mieć osobne
ustawienia dla list, plików i słów. Host wydziela właściwy fragment TOML i
przekazuje tekst parserowi. Nie ma wspólnego obowiązkowego pliku globalnego.

## .gitignore w projektach

Nowi klienci mogą użyć FilesystemSettings::from_toml (funkcja toml):

```toml
[filesystem]
respect_gitignore = true
skip_technical_dirs = true
include_technical_dirs = []
```

- Brak respect_gitignore lub false zachowuje wcześniejszą politykę.
- Aplikacja przekazuje filters i respect_gitignore do nowych funkcji skanowania.
- Nie używaj starego ScanOptions::from_toml dla tej nowej opcji.
- Przykład: [filesystem-gitignore.toml](../examples/filesystem-gitignore.toml).
