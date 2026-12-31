# API dla aplikacji (Rust)

API = funkcje i typy, których może używać inny program.
Nie potrzeba uruchamiać Selio, Edutora, laboratorium ani serwera.

## 1. Które biblioteki wybrać?

| Chcesz | Użyj | Najważniejsze API |
|---|---|---|
| Filtrować listy i szukać nazw | rust-common-search | Settings, Profile, Query, CandidateCorpus |
| Skanować dysk | rust-common-filesystem | roots, home_dir, scan, scan_with_options, walk, Limits |
| Podpowiadać słowa | rust-common-words + search | Index, SourceKind, CandidateMeta |
| Pokazać popularne komendy/rozszerzenia | rust-common-catalog | COMMANDS, EXTENSIONS |
| Własny algorytm nad pojedynczym tekstem | rust-common-matching | moduły literal, smart, path_terms itd. |

Search automatycznie korzysta z matching. Aplikacja nie musi go dodawać osobno.

## 2. Zależności

W Cargo.toml aplikacji użyj publicznego repozytorium i sprawdzonego tagu:

```toml
[dependencies]
rust-common-search = { git = "https://github.com/python-edu/rust-common.git", tag = "v0.1.4" }
rust-common-filesystem = { git = "https://github.com/python-edu/rust-common.git", tag = "v0.1.4" }
rust-common-words = { git = "https://github.com/python-edu/rust-common.git", tag = "v0.1.4" }
rust-common-catalog = { git = "https://github.com/python-edu/rust-common.git", tag = "v0.1.4" }
```

- Dodaj tylko potrzebne pozycje. Nazwy i wersje wszystkich używanych modułów przypinaj do tego samego tagu.
- Publiczna zależność nie wymaga dostępu do prywatnego mygit.
- Sprawdź najpierw `git ls-remote https://github.com/python-edu/rust-common.git refs/tags/v0.1.4`.
- Commituj Cargo.lock w aplikacji. Nie przypinaj branch develop jako wersji produkcyjnej.
- Zależność `path` jest przydatna tymczasowo w worktree, np. `../../rust-common/crates/search` z `~/tools/worktrees/edutor-matching`. Nie commituj jej jako zależności wydania.
- Parser TOML jest domyślną funkcją Cargo. Możesz wyłączyć ją przez `default-features = false` dla search/filesystem i używać typów Rust.

## 3. Proste wyszukiwanie listy

```rust
use rust_common_search::{CandidateCorpus, Profile, Query, Settings};
use std::sync::atomic::AtomicBool;

fn main() {
    let stop = AtomicBool::new(false);
    let corpus = CandidateCorpus::new(vec![
        "config.toml".into(),
        "src/main.py".into(),
        "docs/config.md".into(),
    ]);
    let settings = Settings::preset(Profile::Files);
    let query = Query::for_size("config", settings, Some(corpus.values().len()))
        .expect("poprawny wzorzec");
    let (result, _stats) = corpus.search(&query, &stop).expect("wyszukiwanie");
    println!("Wszystkie trafienia: {}", result.total_matches);
    for hit in result.hits {
        println!("{}: {}", hit.index, hit.value);
        let _ranges = query.match_ranges(hit.value);
    }
}
```

- Selector: dowolna lista (np. aplikacje, komendy, linie tekstu).
- Files / Directories: nazwy i ścieżki, bliskość korzenia.
- Completion: słowa i identyfikatory, priorytet źródła i częstotliwość.
- Mała lista: można użyć też `Query::search(["abc", "def"], &stop)`.
- Przygotuj corpus raz; kolejne wzorce tworzą kolejne Query.
- `total_matches` liczy wszystkie trafienia, `hits` jest ograniczone przez limit.
- `match_ranges` zwraca przedziały bajtów UTF-8; nie indeksy znaków.

## 4. Pliki lub katalogi

```rust
use rust_common_filesystem::{scan, Kind, Limits};
use rust_common_search::{CandidateCorpus, Profile, Query, Settings};
use std::{path::Path, sync::atomic::AtomicBool};

fn find(root: &Path) {
    let stop = AtomicBool::new(false);
    let found = scan(root, Kind::Files, Limits::default(), &stop)
        .expect("skan korzenia");
    let corpus = CandidateCorpus::new(found.values);
    let query = Query::for_size(".py", Settings::preset(Profile::Files),
        Some(corpus.values().len())).expect("wzorzec");
    let (result, _) = corpus.search(&query, &stop).expect("wyszukanie");
    for hit in result.hits {
        println!("{}", found.root.join(hit.value).display());
    }
    // found.stats opisuje ograniczenia skanowania.
}
```

Dla katalogów zmień Kind na Directories i profil na Directories.
Nie otwieraj elementu na podstawie samego tekstu zapytania; powiąż trafienie z właściwym korzeniem i danymi hosta, sprawdź przed wykonaniem akcji.
Skanowanie nie jest obserwatorem zmian; odświeżanie organizuje aplikacja.

### Natywne odkrywanie wpisów (od filesystem 0.1.1)

`scan` nadal zwraca jednorodną listę względnych napisów. Gdy potrzebujesz
mieszanych typów, nie-UTF-8, linków lub wyników w trakcie skanowania, użyj
`walk` (tag repozytorium v0.1.1 po publikacji).

```rust
use rust_common_filesystem::{walk, EntryKind, Limits, WalkOptions};
use std::{path::Path, sync::atomic::AtomicBool};
fn discover(root: &Path) {
    let stop = AtomicBool::new(false);
    let options = WalkOptions::default();
    let stats = walk(root, Limits::default(), &options, &stop, |entry| {
        let path = root.join(entry.relative);
        println!("{:?}: {}", entry.kind, path.display());
        true // false: odbiorca zakończył pracę
    }).expect("skan");
    println!("Wpisy: {}, limit: {:?}", stats.candidates, stats.limit);
}
```

- WalkOptions: filters (ScanOptions), hidden_files, hidden_directories,
  include_links, cross_mounts. Domyślne opcje pomijają ukryte i techniczne
  katalogi, zwracają linki i nie przekraczają montowań Linux.
- EntryKind: File, Directory, Link, BrokenLink. Entry.relative to PathBuf.
- Dla istniejącego klienta przekaż jego ustawienia jawnie, nie zmieniaj
  konfiguracji hosta. Limits::unbounded jest tylko jawną, kompatybilną
  polityką klienta kontrolującego zasoby; nowe użycia zaczynają od default.
- Callback jest synchroniczny. Zlecaj walk na wątku roboczym, przesyłaj
  natywne wpisy do hosta. Zamknięty odbiorca powinien zwrócić false.
- Anulowany skan nie jest kompletny. Chronione katalogi poświadczeń nie są
  przeszukiwane również po ręcznym wybraniu korzenia. Żaden link nie jest
  użyty do rekurencji.
- Nie wykonuj akcji na lossy wyświetlanej nazwie; zachowaj oryginalny PathBuf.

## 5. Uzupełnianie słów (bez LSP)

```rust
use rust_common_words::{Index, SourceKind};
use rust_common_search::{CandidateCorpus, CandidateMeta, Profile, Query, Settings};
use std::sync::atomic::AtomicBool;

fn main() {
    let stop = AtomicBool::new(false);
    let mut index = Index::default();
    index.replace("main.py", 1, SourceKind::CurrentBuffer, "def get_value(): pass");
    index.replace("helpers.py", 1, SourceKind::Project, "get_value get_config");
    let (values, meta): (Vec<_>, Vec<_>) = index.words()
        .map(|(value, m)| (value.to_owned(), CandidateMeta {
            priority: m.priority, frequency: m.frequency,
        }))
        .unzip();
    let corpus = CandidateCorpus::new_with_metadata(values, meta, &stop)
        .expect("przygotowanie słów");
    let q = Query::new("get", Settings::preset(Profile::Completion))
        .expect("wzorzec");
    let (result, _) = corpus.search(&q, &stop).expect("podpowiedzi");
    for hit in result.hits { println!("{}", hit.value); }
}
```

- `replace(id, revision, kind, text)` aktualizuje tylko dane danego źródła; odrzuca tę samą lub starszą rewizję aktualnie zarejestrowanego ID.
- Ten sam ID dla bufora i jego pliku, nowa rewizja dla nowszej treści. Po zamknięciu bufora przywróć wersję dyskową z nowszą rewizją albo usuń źródło.
- `remove(id)` usuwa źródło; host musi nadal odrzucać spóźnione aktualizacje (po usunięciu biblioteka nie zachowuje tombstone).
- `words()` pożycza scalony indeks, `snapshot()` daje własność danych.
- Przy zmianie źródeł odśwież CandidateCorpus; metadane muszą mieć identyczną liczbę i kolejność jak wartości.
- Host odpowiada za odczyt wyłącznie właściwych tekstów z projektu, limity, anulowanie, pozycję kursora, zastąpienie zakresu i undo.
- Przed zmianą domyślnego trybu Edutora porównaj dotychczasowe podpowiedzi. Nie utożsamiaj leksyki z LSP.

## 6. Config, błędy, tło i strony

- `Settings::from_toml(text, Settings::preset(profile))` / `ScanOptions::from_toml(text)` — parser opcjonalnego TOML. Kod hosta zachowuje poprzednie poprawne ustawienia po błędzie.
- `Query::new` / `for_size` zwracają Result z opisem błędnego wzorca/ustawienia.
- `CandidateCorpus::new_cancellable` i wyszukiwanie przyjmują AtomicBool; ustaw true, by przerwać. Dla każdej nowej pracy użyj nowego znacznika.
- `search_progressive(&query, &stop, &mut callback)` — podglądy niepełnych wyników; końcowy Result jest autorytatywny. Nie modyfikuj GUI bezpośrednio z wątku roboczego.
- `search_page_after(&query, &stop, last_index)` — kolejna strona; tylko ten sam zbiór, zapytanie i konfiguracja. None oznacza nieważny indeks/nietrafiony kandydat; pusta strona oznacza koniec. Nie używaj starego indeksu po odświeżeniu.
- Wyniki pożyczają tekst z wejścia; do przekazania między zadaniami można zachować corpus w Arc i skopiować potrzebne indeksy/wartości. Indeks nie jest globalnym ID.
- Anulowanie biblioteki nie zastępuje odrzucania starych rewizji hosta. Używaj wątku roboczego; UI zachowuje ID zaznaczonego elementu.

## 7. Pełny katalog nazw i granica API

Rustdoc jest odpowiednikiem dokumentacji pakietu Pythona. Zawiera wszystkie
publiczne typy, pola, warianty, funkcje, metody, argumenty i typy zwracane;
komentarze `///` opisują działanie, błędy i warunki użycia.
`just api-docs` generuje katalog w `target/doc/`. Przykłady z dokumentacji
są testowane przez `just test`. Brak komentarza do publicznego elementu
jest błędem kompilacji (`deny(missing_docs)` we wszystkich pięciu bibliotekach).

| Biblioteka | Zalecane API aplikacji |
|---|---|
| search | Profile, Mode, Case, Quality, Sort, Strategy, Settings, Query, Candidate, CandidateCorpus, CandidateMeta, Hit, Results, Cancelled |
| filesystem | Kind, Limits, ScanOptions, Stats, Scan, ScanError, RootChoice, home_dir, roots, scan, scan_with_options, scan_project_text, project_text_name, walk, WalkOptions, Entry, EntryKind |
| words | Index, SourceKind, Word, WordMeta, tokens |
| catalog | Command, Extension, COMMANDS, EXTENSIONS |
| matching | Niskopoziomowo: literal, contiguous, path_terms, smart, regex_query, typo, accent; typowy klient korzysta z search |

ConfigError w search/filesystem jest dostępny z włączonym Cargo feature toml.
Plan, SearchReuse, resolved_quality, typo_edit_budget i surowe oceny służą
diagnostyce: można je wyświetlać, ale nie kodować progów wykonania na ich podstawie.

Wewnętrzne połączenia między skrzynkami, np. hybrid::FirstPass, Deferred,
Cache, signature_terms, dot_keys, leaf_constraints, fold_for_search, są
publiczne technicznie, ponieważ search jest osobną biblioteką. Nie są
zalecanym API aplikacji i zostały tak oznaczone w Rustdoc.
Nie ograniczamy widoczności na siłę: złamałoby to współpracę bibliotek.

## 8. Kontrakt wersji

- 0.1.x: poprawki bez świadomego łamania opisanych wyżej punktów wejścia; zmianę powodującą inną politykę trafności opisz i testuj.
- 0.2.0 i kolejne wersje przed 1.0: dopuszczalne nowe kontrakty lub świadomie opisane zmiany API.
- API pomocnicze matching i wewnętrzne strategie/cache nie są gwarantowanym kontraktem integracji. Normalny klient używa search.
- Pełna lista typów/funkcji: `just api-docs` → `target/doc/rust_common_search/index.html` i odpowiednie katalogi pozostałych modułów. Do publikacji tagu służy lokalne `just prepare-docs TAG`, potem obowiązuje dotychczasowe SCP i generate-docs.
- Inne języki (np. Kotlin/Python) wymagają osobnego adaptera lub bindings. Nie ma obecnie API HTTP, C ABI ani JNI.

Zobacz [tutorial użytkownika](SEARCH-TUTORIAL.md) i [konfigurację](CONFIGURATION.md).

## 9. Opcjonalne .gitignore (filesystem 0.1.2)

Nowe funkcje używają tego samego skanera; argument respect_gitignore jest bool.

```rust
use rust_common_filesystem::{
    scan_with_gitignore, scan_project_text_with_gitignore, walk_with_gitignore,
    Kind, Limits, ScanOptions, WalkOptions, ScanError,
};
use std::{path::Path, sync::atomic::AtomicBool};

fn discover(root: &Path) -> Result<(), ScanError> {
    let stop = AtomicBool::new(false);
    let options = ScanOptions::default();
    let files = scan_with_gitignore(root, Kind::Files, Limits::default(),
        &options, true, &stop)?;
    let _words_sources = scan_project_text_with_gitignore(root, Limits::default(),
        &options, true, &stop)?;
    let _stats = walk_with_gitignore(root, Limits::default(),
        &WalkOptions::default(), true, &stop, |entry| {
            println!("{:?}", entry.relative);
            true
        })?;
    println!("{}", files.values.len());
    Ok(())
}
```

- scan_with_gitignore: względne napisy UTF-8 (pliki lub katalogi), uporządkowane jak wcześniej.
- scan_project_text_with_gitignore: potencjalne pliki źródłowe dla indeksu słów. Aby zachować pozostałą politykę scan_project_text, przekaż ScanOptions::all(); ScanOptions::default() dodatkowo stosuje techniczne wykluczenia.
- walk_with_gitignore: natywne wpisy (pliki, katalogi, opcjonalne linki), progresywnie; false z callback przerywa skan.
- true: respektuje .gitignore; false: zachowanie dotychczasowe. Stare sygnatury scan, scan_with_options, scan_project_text i walk pozostają bez zmian, także struktury opcji i Stats.
- Przy włączonej funkcji toml: FilesystemSettings::from_toml(text) zwraca filters i respect_gitignore. Stary ScanOptions::from_toml nadal odrzuca nowe/nieznane klucze.
- Stats::excluded_dirs obejmuje także pominięcia .gitignore; Stats::filtered_files obejmuje pominięte pliki/linki. Stats::inaccessible liczy błąd reguł raz na plik. Zachowujemy poprawne reguły, jeśli możliwe, i nie zwracamy błędu całego skanu tylko z powodu uszkodzonej reguły. Klient może pokazać ostrzeżenie o niepełnej weryfikacji.
- Zakres to wybrany korzeń i jego potomkowie (nie katalogi nadrzędne), także poza repozytorium Git. Brak globalnych wykluczeń, .git/info/exclude, śledzenia indeksu i odczytu core.ignoreCase; dopasowanie reguł rozróżnia wielkość liter. Wzorce tekstowe UTF-8, obsługiwane przez ignore. Nieśledzony i śledzony plik są filtrowane tak samo.
- Reguły obowiązują w danym skanie od chwili odczytu; kolejne skanowanie uwzględnia zmiany. Kopiowanie/odczyt kandydatów i obsługa błędów należą do aplikacji. Anulowanie sprawdzane między wpisami i liniami reguł; operacje systemowe i pojedyncza kompilacja matchera nie są przerywalne wewnętrznie.

## 10. Źródła podpowiedzi (words 0.1.1)

```rust
use rust_common_words::{Index, SourceKind};

let mut index = Index::default();
index.replace("id-25", 1, SourceKind::Project, "print print");
index.replace("id-9", 1, SourceKind::CurrentBuffer, "print");
let info = index.source_info("print").unwrap();
assert_eq!(info.best_source_id, "id-9");
assert_eq!(info.other_sources, 1);
assert_eq!(info.frequency, 1);
```

- `Index::source_info(word: &str) -> Option<SourceInfo<'_>>`: identyfikator
  najlepszego źródła, jego rodzaj (`kind`), liczba wystąpień w tym źródle
  (`frequency`) i liczba pozostałych różnych źródeł (`other_sources`).
- Priorytet: bieżący bufor > inny bufor > projekt > słownik. Przy równym
  priorytecie wygrywa większa częstotliwość w źródle, potem najmniejszy
  identyfikator w leksykograficznym porządku Rust (bez locale).
- Podaj **oryginalne słowo z wyniku**, nie wzorzec ani znormalizowane słowo.
  Brak słowa daje None. Identyfikator jest pożyczony z indeksu.
- Najpierw wyszukaj i ogranicz wyniki, np. do ośmiu. Dopiero wtedy pobierz
  informacje o źródłach w tym samym stanie indeksu. Przy pracy asynchronicznej
  host sprawdza aktualność rewizji; jeśli trzeba, kopiuje zwrócony identyfikator.
- Bez zmian w WordMeta, words(), snapshot(), replace() i remove(), bez
  nowych zależności lub danych w trwałym indeksie. Nie wpływa na ranking.
- Nazwy plików, słowników, nie zapisanych buforów i sposób wyświetlania
  należą do hosta. Ten sam ID bufora i pliku liczy się jako jedno źródło.
