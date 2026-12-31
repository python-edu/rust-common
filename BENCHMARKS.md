# Testy i benchmarki

Uruchamiaj z katalogu repozytorium. Nie instalują Selio/Edutora.

| Polecenie | Co sprawdza |
|---|---|
| `just test` | wszystkie testy i warianty bez funkcji TOML |
| `just build` | wydajnościowa kompilacja workspace |
| `just api-docs` | dokumentacja typów i funkcji Rust |
| `just prepare-docs TAG` | lokalne przygotowanie dokumentacji z czystego tagu (bez publikacji sieciowej) |
| `just lab` | okno testów manualnych, automatyczny lokalny log |
| `just lab-auto` | stałe dane, wszystkie kategorie i tryby |
| `just lab-auto-large` | duże stałe zbiory |
| `just benchmark` | różne rozmiary zbioru, do miliona |
| `just lab-ranking` | ranking i różne limity z zachowaniem kolejności |
| `just lab-incremental` | kolejne zmiany wzorca |
| `just lab-words-revisions` | zmiana bufora przy wielu źródłach |
| `just lab-quality` | regex, wiele członów, 300 tys. ścieżek |
| `just walk-benchmark` | skan 20 tys. plików, pierwszy wpis, zgodność z listami UTF-8 |
| `just lab-home` | automatyczne odtworzenie realnych zapytań, fzf/fd |
| `just lab-home-fast` | to samo bez konkurencyjnych CLI |

## Raport

Na Linuxie:

```bash
set -o pipefail
just test 2>&1 | tee "$HOME/Pobrane/rust-common-tests.txt"
```

Laboratorium samo zapisuje raporty do Pobrane / Windows Downloads.
Replay używa prywatnego manifestu `rust-common-home-cases.json`.
Nie commituj manifestu ani raportów z prawdziwymi ścieżkami.

## Zasady porównania

- Porównuj te same dane, wzorce, konfigurację, limit, komputer i tryb release.
- Osobno licz: skanowanie, przygotowanie indeksu, pierwszy wynik, całkowite wyszukanie i prezentację.
- Sprawdzaj zbiór wyników, ich kolejność, podświetlenie i niezależne liczniki ścisłych wzorców.
- Porównania fzf/fd mierzą także uruchamianie procesów i różnią się semantyką. Nie traktuj ich jako dowodu globalnej przewagi.
- Wynik ostatniej weryfikacji: [PROJECT_STATUS.md](PROJECT_STATUS.md).

## Koszt .gitignore

`just gitignore-benchmark` tworzy 20 000 syntetycznych plików w 200 katalogach.
Pięć powtórzeń, kolejność włączenia/wyłączenia naprzemienna, trzy scenariusze:
brak reguł, reguły bez trafień, reguły pomijające pliki i poddrzewa.
Log zawiera czas pierwszego wpisu, czas całkowity, visited, liczby wyników
i kontrolę oczekiwanych zbiorów (rodzaj/nazwa/liczba). Porównuj mediany,
nie pojedyncze polecenia. Nie narzucamy niestabilnego czasowego progu
testowi automatycznemu. Porównanie całych list i wyrocznia Git są w testach
integracyjnych. Uruchom benchmark na Linuxie i Windows.

### Wyniki v0.1.3

Mediany pięciu pomiarów, 20 000 plików, bez/z .gitignore:

| Scenariusz | Linux (ms) | Windows (ms) |
|---|---:|---:|
| Brak reguł | 10.506 / 10.717 | 479.172 / 482.346 |
| Brak dopasowań | 10.750 / 18.039 | 480.294 / 533.585 |
| Wykluczenia | 10.137 / 13.333 | 480.318 / 427.782 |

Wszystkie kontrole wyników poprawne.

## Koszt informacji o źródłach słów (words 0.1.1)

`just words-source-benchmark`: 4, 100, 1000 i 10 000 źródeł,
100 różnych symboli na źródło oraz słowa wspólne, rzadkie i z różnych priorytetów.
Osiem już wybranych wyników, pięć naprzemiennych serii po 100 powtórzeń.
Porównanie odczytu dotychczasowych metadanych z odczytem metadanych
i wywołaniem source_info dla każdego wyniku. Raport: mikrosekundy na
całą ósemkę (mediana i maksimum z serii), osobno czas początkowej budowy
indeksu. Wyrocznia z pełnych tekstów poza odcinkiem pomiaru.
Nie jest to pomiar wyszukiwania, prezentacji GUI ani zużycia pamięci.
`just lab-words-revisions` dodatkowo mierzy dotychczasowe aktualizacje
bufora i snapshot. Testy i benchmarki natywne Linux/Windows zaliczone.

### Wyniki v0.1.4

Dodatkowy czas dla ośmiu końcowych podpowiedzi (ms):

| Źródła | Linux | Windows |
|---:|---:|---:|
| 4 | 0.000457 | 0.000251 |
| 100 | 0.004703 | 0.002437 |
| 1000 | 0.082623 | 0.032090 |
| 10000 | 1.070800 | 0.468268 |

Wszystkie kontrole zgodności wyników zaliczone.
