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

Poprzednia baza integracyjna: **v0.1.0**. Opublikowana poprawka
**v0.1.1** uzupełnia filesystem o kompatybilny skan strumieniowy.
Pozostałe biblioteki zachowują wersje 0.1.0. Patrz stan projektu.

Nie udostępniaj raportów z rzeczywistymi ścieżkami użytkownika na serwerze.

## Publiczne repozytorium i licencja

https://github.com/python-edu/rust-common

Wydanie v0.1.2: licencja MIT i publiczna dystrybucja.
Własny kod: [MIT](LICENSE).
Dane SCOWL zachowują własne informacje licencyjne:
test-lab/datasets/SCOWL-COPYRIGHT.txt.

## v0.1.4

Filesystem 0.1.2: opcjonalne respektowanie .gitignore.
Testy Linux i Windows zaliczone. Dotychczasowe API bez zmian.
