# Stan projektu — 30.12.2026

**Etap:** baza biblioteczna po Linuxowych testach regresji. Gotowa do rozpoczęcia integracji, nie gotowy produkt na wszystkich platformach.

## Wydanie filesystem 0.1.2 / tag v0.1.3

- Opcjonalne .gitignore: wspólne przejście, matcher ignore, dziedziczone reguły.
- Nowe funkcje walk_with_gitignore, scan_with_gitignore, scan_project_text_with_gitignore; FilesystemSettings dla TOML. Stare interfejsy bez zmian.
- Linux: 212 wykonań testów. Windows: 37 wykonań testów filesystem. Wszystkie zaliczone, benchmarki zgodne, Rustdoc OK.
- Edutor i Selio nie są modyfikowane w tej zmianie.

## Moduły

| Moduł | Zrealizowane | Pozostało |
|---|---|---|
| matching | 8 trybów, Smart, regex, literówki, akcenty, podświetlenia | doskonalenie na podstawie realnych regresji |
| search | profile, TOML, przygotowany zbiór, ranking, strony, anulowanie, równoległe wykonanie | integracje, testy obciążenia w aplikacjach |
| filesystem | względne ścieżki, korzenie, limity, pominięcia i TOML | natywne sprawdzenie Windows/macOS, ewentualne odświeżanie przy zmianach |
| words | tokeny, rewizje, deduplikacja, priorytet, częstotliwość | połączenie z rzeczywistymi buforami Edutora, bezpieczny odczyt projektu w hoście |
| catalog | popularne polecenia i rozszerzenia | rzeczywiste wykrywanie zainstalowanych aplikacji należy do Selio |
| test-lab | okno, stałe dane, realne korzenie, dziennik, replay i porównania | ciągłe testy i natywne sprawdzenie nowych wersji |

## Ostatnia weryfikacja (Legion / Linux)

- 189 wykonań testów Rust, w tym powtórzenia z innymi funkcjami Cargo: 0 błędów.
- 886/886 zapytań z home: 0 błędów; 32 kontrole końcówek: 0 niezgodności.
- 308 731 plików, 49 484 katalogi w skanowanym zakresie.
- Benchmark 300 tys. ścieżek: zgodność wyników szeregowych, równoległych i progresywnych.
- Mediana zapytania 22,9 ms; poprzednio 28,9 ms. Regex 16,7 ms; poprzednio 33,2 ms.
- Przy `hanower` i `hanow` usunięto szum w zarejestrowanych najlepszych trafieniach.
- `nummpy.html`: 0 → 2 właściwe wyniki; `nummpy.`: 0 → 249.
- Raporty użytkownika pozostają lokalne. Wyniki dotyczą jednej maszyny i wybranego zakresu; liczby trafień nie są pełnymi etykietami trafności.

## Wersja i wdrożenie

- Tag `v0.1.0` opublikowano na mygit (8da96534b72a6e9cbae8de0809417a5bf62aec3e). Filesystem 0.1.1 został opublikowany.
- Kontrakt API: [docs/API.md](docs/API.md); wersja przed 1.0, zmiany oznaczamy nowymi wersjami, aplikacje przypinają tag i Cargo.lock.
- Oba testy kontraktu klienta zaliczone; Rustdoc wygenerowany bez błędów.
- Uzupełniono komentarze publicznego API i dodano kontrolę braku dokumentacji. Wszystkie nowe doctesty zaliczone, Rustdoc wygenerowany bez błędów na Legionie.
- Portal docs.lan: dokumentacja v0.1.0 i wszystkie pięć stron Rustdoc zostały opublikowane i sprawdzone HTTP.
- Nie ma potwierdzonych testów najnowszej wersji na Windows ani macOS. Nie ma JNI/FFI dla Kotlin.
- Licencja własnego kodu: MIT. Słownik testowy ma zachowane informacje licencyjne.

## Kolejność dalszych prac

1. Zweryfikować API i zapisać bazę 0.1.0 w repozytorium i portalu.
2. Edutor: osobny worktree, przypięte zależności, zgodność dotychczasowych operacji.
3. Edutor: podpowiedzi leksykalne i testy Linux/Windows; macOS pilnie z uwagi na zajęcia.
4. Selio: niezależny worktree, integracja wyszukiwania plików, folderów, list.
5. Kolejne zmiany rdzenia wyłącznie z mierzalną potrzebą, bez wymuszania aktualizacji obu aplikacji.


## Zgodność migracji Selio — filesystem 0.1.1 (opublikowany)

- Selio potrzebuje mieszanych natywnych wpisów, linków/uszkodzonych linków, osobnych filtrów ukrytych plików/katalogów i strumieniowego skanu. API 0.1.0 nie mogło zastąpić istniejącego skanera.
- Dodano walk i wspólne przejście dla starego i nowego API; pozostałe biblioteki i algorytmy dopasowania bez zmian.
- Przypadki testowe: kolejność płytkich wyników, natywne ścieżki, filtry, wykluczenia chronione, linki, anulowanie, limity, zgodność zbioru ze starym API.
- Benchmark syntetyczny: czas pierwszego wpisu i pełnego przejścia; porównanie zbiorów, nie deklaracja przewagi nad istniejącym Selio.
- Legion: 195 wykonań testów zaliczonych, Rustdoc OK, benchmark zgodności OK. Windows/macOS natywnie pozostają do sprawdzenia.
- Po testach: tag v0.1.1 i aktualizacja dokumentacji portalu; dopiero potem podmiana skanera Selio z zachowaniem konfiguracji i dotychczasowego interfejsu. Edutor może niezależnie pozostać na v0.1.0.

## Potwierdzona publikacja v0.1.1

- Commit d90e07f, opublikowany na mygit.
- Dokumentacja i API wszystkich pięciu modułów dostępne na docs.lan.
- Selio: 51 testów podstawowych, 69 pełnych, release build OK.
- Edutor może nadal korzystać z v0.1.0.

## Rust Common v0.1.2

- Licencja MIT.
- Publiczny adres zależności na GitHubie.
- Dotychczasowe algorytmy, API i wersje poszczególnych modułów bez zmian.
- Legion: 195 wykonań testów zaliczonych, Rustdoc OK.

## Wydanie words 0.1.1 / tag v0.1.4

- Dodano API source_info identyfikujące najlepsze źródło słowa.
- Ranking, dotychczasowe API i struktura indeksu bez zmian.
- Brak nowych zależności.
- Linux: 229 wykonań testów. Windows: 11 testów words. Wszystkie zaliczone. Benchmarki i Rustdoc OK.
- Edutor i Selio pozostają bez zmian.
