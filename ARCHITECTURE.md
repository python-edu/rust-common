# Architektura

## Zależności

```text
Edutor / Selio / inny klient
  ├─ search ── matching
  ├─ filesystem
  ├─ words
  └─ catalog

test-lab ── biblioteki (nie odwrotnie)
```

- **matching** — ocena pojedynczego tekstu, reguły i przedziały dopasowania.
- **search** — publiczny punkt wejścia do wyszukiwania list; profile, rankingi, przygotowane dane, anulowanie i strony.
- **filesystem** — dostęp do nazw i metadanych systemu plików; bez zależności od search.
- **words** — indeks tekstów dostarczonych przez hosta; bez I/O, search i LSP.
- **catalog** — stałe listy referencyjne; nie wykrywa zainstalowanych programów.
- **test-lab** — niezależne narzędzie z opcjonalnym GUI, nie biblioteka produkcyjna.

## Przepływ danych

1. Host wybiera zakres i dostarcza teksty (np. nazwy plików, aplikacji, wierszy lub słów).
2. Przygotowuje niezmienny `CandidateCorpus` lub przekazuje małą listę bezpośrednio.
3. Użytkownik zmienia wzorzec: host tworzy `Query` i uruchamia wyszukiwanie na tym samym zbiorze.
4. Search zwraca liczbę wszystkich dopasowań oraz ograniczoną, posortowaną listę trafień z indeksami.
5. Host pobiera podświetlenia tylko dla wyświetlanych wierszy i obsługuje wybór.

## Reguły techniczne

- Kanał danych oddzielony od dopasowania i interfejsu. Brak globalnej konfiguracji.
- Przygotowany zbiór przechowuje oryginalne napisy, metadane, sygnatury i opcjonalny indeks fragmentów z kropką. Przy zmianie danych powstaje nowy zbiór.
- Filtr nie może usuwać prawidłowych trafień. Nigdy nie budujemy następnego zapytania wyłącznie z poprzedniego top-k.
- Ranking ma jeden komparator; regex może korzystać z selekcji partiami, a równoległe wykonanie scala uporządkowane strony. Wewnętrzna strategia nie zmienia wyniku.
- Korekty wykorzystują ograniczone cache na zapytanie i już obliczone oceny członów; brak globalnego mnożenia cache.
- Wątek UI nie wykonuje kosztownej pracy; host obsługuje identyfikatory rewizji, odrzucanie spóźnionych odpowiedzi i stabilny wybór.
- Identyfikator w wyniku jest indeksem w konkretnym zbiorze — nie trwałym ID pliku lub dokumentu.
- Wyszukiwanie jest synchroniczne dla wywołującego; równoległość wewnętrzna nie zastępuje pracy w tle w aplikacji.
- API Rust (nie usługa HTTP); niższe typy implementacyjne matching nie są domyślnym kontraktem integracji. Szczegóły: [API](docs/API.md).
