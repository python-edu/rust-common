# Stan projektu — 30.12.2026

**Etap:** baza biblioteczna po Linuxowych testach regresji. Gotowa do rozpoczęcia integracji, nie gotowy produkt na wszystkich platformach.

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

- Kod ma wersję Cargo 0.1.0; tag `v0.1.0` i publikacja na mygit wymagają potwierdzenia po teście dokumentacji/API.
- Kontrakt API: [docs/API.md](docs/API.md); wersja przed 1.0, zmiany oznaczamy nowymi wersjami, aplikacje przypinają tag i Cargo.lock.
- Oba testy kontraktu klienta zaliczone; Rustdoc wygenerowany bez błędów.
- Uzupełniono komentarze publicznego API i dodano kontrolę braku dokumentacji. Wszystkie nowe doctesty zaliczone, Rustdoc wygenerowany bez błędów na Legionie.
- Portal docs.lan: lokalne przygotowanie przez `just prepare-docs v0.1.0`, publikacja istniejącym SCP i generate-docs; oczekuje potwierdzenia.
- Nie ma potwierdzonych testów najnowszej wersji na Windows ani macOS. Nie ma JNI/FFI dla Kotlin.
- Licencja własnego kodu do jawnego ustalenia przed publikacją poza prywatną infrastrukturą. Słownik testowy ma zachowane informacje licencyjne.

## Kolejność dalszych prac

1. Zweryfikować API i zapisać bazę 0.1.0 w repozytorium i portalu.
2. Edutor: osobny worktree, przypięte zależności, zgodność dotychczasowych operacji.
3. Edutor: podpowiedzi leksykalne i testy Linux/Windows; macOS pilnie z uwagi na zajęcia.
4. Selio: niezależny worktree, integracja wyszukiwania plików, folderów, list.
5. Kolejne zmiany rdzenia wyłącznie z mierzalną potrzebą, bez wymuszania aktualizacji obu aplikacji.
