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


## Skanowanie natywne (filesystem 0.1.1)

- Jeden mechanizm odwiedzania drzewa (`visit_tree`), bez drugiej kopii filtrów.
- `scan` / `scan_with_options` / `scan_project_text`: dotychczasowe listy UTF-8, najpierw w głąb, sortowanie po zakończeniu.
- `walk`: natywne względne PathBuf i typ wpisu, w szerz od najpłytszych poziomów; callback bez magazynowania listy wynikowej w bibliotece.
- Linki mogą być zwracane, nigdy nie są rekurencyjnie przeszukiwane. Niezależne przełączniki ukrytych plików i katalogów, również Windows, oraz istniejące filtry techniczne.
- Domyślne limity i granice montowań pozostają. Jawny klient może zachować wcześniejszą politykę skanowania wybranego korzenia, a zgłaszane limity nie mogą być ignorowane. Chronione magazyny oraz systemowe katalogi native walk pozostają niedostępne.
- Anulowanie przez AtomicBool lub false z callbacku; odbiorca kontroluje backpressure i ważność wyników.

## Reguły ignorowania projektu

Wspólne przejście filesystem pozostaje odpowiedzialne za BFS/DFS, typy
wpisów, obowiązkowe filtry, limity i anulowanie. Moduł ignore_rules używa
ignore::gitignore::GitignoreBuilder, nie wykonuje dodatkowego skanu i nie
uruchamia Git. Każdy odwiedzany katalog sprawdza własny .gitignore tylko
przy wejściu. Poziomy z regułami są współdzielone przez Rc między ramkami
DFS lub kolejką BFS; katalogi bez reguł dziedziczą ten sam łańcuch.
Najbliższy pasujący poziom wygrywa, a wynik Ignore dla katalogu zatrzymuje
całe poddrzewo. Po wyłączeniu funkcji nie ma I/O dotyczącego .gitignore.

## Identyfikacja źródeł słów

`Index::source_info` używa istniejącego agregatu do odczytu najlepszego
priorytetu i liczby różnych źródeł. Przechodzi tylko raz po mapie źródeł,
sprawdza liczniki słowa wyłącznie w źródłach najlepszego priorytetu
i kończy po znalezieniu wszystkich takich źródeł. Brak nowych pól indeksu,
alokacji, tokenizacji lub I/O; wynik zawiera pożyczony ID. Koszt jednego
zapytania: wyszukanie w agregacie i w najgorszym przypadku O(S) odwiedzin
źródeł (oczekiwany stały koszt dostępu do pojedynczej mapy HashMap).
Dla K końcowych wyników najwyżej O(K*S) odwiedzin, bez wpływu na ranking
czy aktualizację indeksu. Host synchronizuje wyniki z rewizją indeksu.
