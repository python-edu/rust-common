# Rust Common

Wspólne biblioteki Rust dla Selio, Edutora i innych aplikacji.
Nie jest to osobna aplikacja ani usługa uruchamiana w tle.

| Biblioteka | Do czego służy |
|---|---|
| matching | Dopasowanie tekstu, literówki, podświetlanie i naturalna kolejność |
| search | Wyszukiwanie i ranking całych list |
| filesystem | Odkrywanie plików i folderów |
| words | Słowa z buforów, projektów i słowników |
| catalog | Listy popularnych poleceń i rozszerzeń |

Każdy projekt wybiera tylko potrzebne biblioteki. Nie kopiuje ich kodu.

## Dokumentacja

- [Wymagania](REQUIREMENTS.md) — co ma działać.
- [Stan projektu](PROJECT_STATUS.md) — co działa, co pozostało.
- [Architektura](ARCHITECTURE.md) — za co odpowiadają moduły.
- [API i integracja](docs/API.md) — zależności Cargo, przykłady Rust.
- [Tutorial wyszukiwania](docs/SEARCH-TUTORIAL.md) — dla użytkowników.
- [Konfiguracja TOML](docs/CONFIGURATION.md) — gotowe ustawienia.
- [Rozwój i publikacja](DEVELOPMENT.md) — praca teraz i po przerwie.
- [Testy i benchmarki](BENCHMARKS.md) — jak sprawdzać jakość.
- [Laboratorium](test-lab/README.md) — niezależne narzędzie testowe.
- [Archiwum ustaleń](docs/history/2026-12-30/) — wcześniejsze wymagania i decyzje; nie są bieżącą instrukcją.

## Szybki start dla programisty

W katalogu repozytorium (Rust/Cargo, Just):

```sh
just test
just lab
just api-docs
```

Planowana pierwsza wersja integracyjna: **0.1.0**. Jej publikacja i
testy w aplikacjach są osobnymi krokami (patrz stan projektu).

Nie udostępniaj raportów z rzeczywistymi ścieżkami użytkownika na serwerze.
