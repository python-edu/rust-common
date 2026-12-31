# Wymagania Rust Common

Obowiązujące wymagania po testach z 30.12.2026.
Stan realizacji: [PROJECT_STATUS.md](PROJECT_STATUS.md).
Dotychczasowe szczegółowe ustalenia: [archiwum](docs/history/2026-12-30/REQUIREMENTS.md).

## 1. Moduły i platformy

- Niezależne biblioteki Rust: matching, search, filesystem, words, catalog.
- Selio i Edutor są klientami, a nie zależnościami bibliotek.
- Wspólny kod rozwijamy raz. Klienci przypinają konkretną wersję i aktualizują się niezależnie.
- Brak zależności rdzenia od GUI, TUI, terminala, menedżera okien, LSP i serwera.
- Linux (także Wayland), Windows i macOS: wspólny rdzeń; natywne testy na każdym docelowym systemie.
- Android/Kotlin: ewentualna osobna integracja przez jawnie zaprojektowaną warstwę JNI/FFI; nie jest częścią wersji 0.1.0.
- Interfejs użytkownika, skróty, uruchamianie programów, okna, hasła, historii recent, akcje i edycja dokumentu należą do aplikacji.

## 2. Dopasowanie

- Domyślny Smart: trafne wyniki bez konfiguracji, łączy dokładne trafienia, początki, fragmenty, inicjały, fuzzy i ograniczone korekty.
- Osiem trybów: Smart, Exact, Prefix, Substring, Terms, Fuzzy, Typo, Regex.
- Profile: selector, files, directories, completion; kolejne tylko wtedy, gdy wymagają odrębnej polityki.
- Smart łączy człony spacją (wszystkie muszą pasować), niezależnie od kolejności.
- Pliki/katalogi: nazwa i ścieżka; nazwa ma pierwszeństwo, bliskość korzenia pomaga przy porównywalnych trafieniach.
- `7 foto` znajduje 7, 07, 107, 117, 70 itd.; `19/` także 119/ i 8219/. Całe liczby mają pierwszeństwo.
- `.py` = dosłowny fragment, także .py.bak; `*.py` i `.py$` = końcówka nazwy. `*.py*` = fragment nazwy. `^name` = początek.
- Wzorce glob i kotwice dotyczą całej nazwy/jej granic; separator pozwala wskazać ścieżkę. Bez fuzzy dla tych warunków.
- Regex działa na całym tekście kandydata, w tym ścieżce względnej. Jawny tryb Regex lub `r:...` w Smart; kilka warunków można łączyć. Alternatywy przez regex. Bez milczącego powrotu do fuzzy dla błędnego regex.
- Fuzzy jednego słowa nie może składać przypadkowych liter z różnych składników ścieżki.
- Korekty: sąsiednia zamiana, dodanie, usunięcie, zamiana znaku; ograniczony budżet. Smart ostrożniejszy od jawnego Typo.
- `hanower` ma odnajdywać Hanover/Hannover bez szumu handler/answer; `nummpy.html` naprawia nazwę przed dosłownym .html, także .html.bak.
- Rozpoznawanie wariantów my_share, my-share, myshare i akcentów; zachowanie oryginalnego zapisu.
- Domyślne Adaptive Case preferuje zgodną pisownię, lecz nie odrzuca poprawnych trafień z inną wielkością liter. Regex zachowuje własną regułę.
- Dokładne, stabilne sortowanie; naturalna kolejność cyfr i Unicode. Podświetlenie jako przedziały bajtów UTF-8 oryginalnego tekstu (granice grafemów).

## 3. Wydajność

- Kompiluj zapytanie raz, oddziel ranking od podświetlania.
- Dobieraj wykonanie do rozmiaru i rodzaju danych: mały zbiór, home, dysk, wiele plików. Domyślna jakość Balanced nie zmienia trafień przez sam rozmiar.
- Używaj przygotowanego zbioru kandydatów, filtrów bez utraty trafień, ograniczonych cache, top-k i równoległości tam, gdzie pomiary uzasadniają.
- Nie skanuj dysku na każde naciśnięcie klawisza; odświeżaj zbiór na zmianę danych.
- Limit prezentacji nie ogranicza liczby wszystkich trafień; umożliwiaj stronicowanie.
- Identyczne rezultaty końcowe dla bezpośredniej i przygotowanej ścieżki, pracy szeregowej, równoległej i progresywnej.
- Możliwość anulowania, cząstkowe wyniki; host identyfikuje rewizję zapytania i nie stosuje przestarzałych wyników.
- Badaj jakość i czas niezależnie. fzf/fd/legacy to punkty odniesienia, nie gwarantowana przewaga.

## 4. System plików

- Skan wybranego korzenia, home, dostępnych dysków/montowań, plików albo katalogów; ścieżki względne.
- Bez odczytu treści w zwykłym skanie; bez wchodzenia w symlinki, reparse points, magazyny poświadczeń i domyślnie zagnieżdżone montowania na Linuxie. Jawna polityka kompatybilnego skanu może pozwalać na montowania w wybranym zakresie. Nie dotyczy to chronionych katalogów.
- Domyślnie pomijaj katalogi techniczne. TOML pozwala włączyć pojedyncze lub wszystkie; obowiązkowych wykluczeń poświadczeń nie wolno wyłączyć.
- Skan natywny ma obsługiwać razem pliki, katalogi, zwykłe i uszkodzone linki (bez rekurencji do celu), niezależną widoczność ukrytych plików i katalogów (w tym atrybut Windows), oryginalne PathBuf także dla nie-UTF-8 oraz stopniowe przekazywanie płytkich wyników.
- Jeden wspólny mechanizm przejścia; zachowaj kontrakt listowego API 0.1.0.
- Przerwij skan na flagę anulowania lub odmowę dalszego odbioru. Host może stosować jawne limity lub zachować wcześniejszą politykę zakresu; osiągnięcie limitu nie jest pełnym wynikiem.
- Raportuj limity, brak dostępu i pominięcia. Nie obiecuj pełnego indeksu dysku.
- Skan projektu dla słów węższy; tylko jawnie wybrane projekty, limity, bez plików binarnych i wrażliwych. Za bezpieczny odczyt treści odpowiada host.

## 5. Słowa

- Źródła: bieżący bufor, otwarte bufory, pliki projektu, słowniki.
- Aktualizuj dane przez identyfikator dokumentu i rosnącą rewizję; nie składaj całego indeksu na każdą zmianę.
- Niezapisany bufor ma zastępować kopię dyskową, nie dublować jej.
- Zachowaj oryginalne identyfikatory, częstotliwość i priorytet źródła. Nie wstawiaj podpowiedzi bez akceptacji przez użytkownika.
- Bez LSP: uzupełnianie leksykalne, nie analiza składni, typów i członów obiektów.
- Edutor zachowuje dotychczasową politykę do momentu jawnej zmiany po testach; snippety, słowa kluczowe i składnia mogą mieć osobnych dostawców.

## 6. Konfiguracja

- Typowane API bez zależności od formatu pliku. Opcjonalny TOML: proste domyślne ustawienia oraz niezależne nadpisania.
- Weryfikuj klucze, typy i zakresy; błędna konfiguracja nie zastępuje ostatniej poprawnej.
- Host wybiera profil, dokument, ścieżkę konfiguracji i zachowuje inne ustawienia.
- Brak wykonywania kodu z TOML.

## 7. Testy i wydawanie

- Automatyczne testy każdego modułu, stałe zestawy małe/duże z Unicode, datami, cyframi, nazwami i literówkami.
- Niezależne laboratorium GUI: tryb/dane/korzeń, podświetlenia, wszystkie trafienia, strony, lokalne raporty bez ręcznego zapisu.
- Automatyczne odtwarzanie realnych zapytań i porównania z fzf/fd, gdy dostępne. Raporty do Pobrane/Downloads; bez wysyłania automatycznie.
- Przed wydaniem: testy regresji, niezależne kontrole ścisłych wzorców, porównanie wyniku i rankingu, benchmark.
- W repozytorium: źródła, dokumentacja, przykłady, lockfile, testy i licencje danych. Bez raportów prywatnych i plików wynikowych.
- Każda publiczna nazwa w bibliotekach ma komentarz Rustdoc: działanie, argumenty, wynik, istotne błędy i ograniczenia. Brak dokumentacji blokuje kompilację. API aplikacji odróżnione od wewnętrznych połączeń między bibliotekami.
- Dokumentacja użytkownika krótka, po polsku, wspólna dla klientów. Publikowana na docs.lan zgodnie z mechanizmem istniejącego portalu.

## 8. Reguły .gitignore (filesystem 0.1.2)

- Opcjonalna polityka od wybranego korzenia projektu: .gitignore w korzeniu i odwiedzanych podkatalogach. Używać biblioteki Rust ignore do składni Git; bez własnego parsera globów.
- Najbliższy pasujący plik reguł ma pierwszeństwo, ostatni pasujący wzorzec w pliku wygrywa; pominięty katalog nie jest otwierany.
- Negacje nie znoszą zabezpieczeń, wykluczeń technicznych, filtrów ukrytych wpisów ani polityki plików tekstowych projektu.
- Dotychczasowe API i konfiguracja zachowują działanie. Nowe API i TOML jawnie włączają respektowanie reguł.
- Wczytywać i kompilować reguły raz na katalog podczas skanu; dziedziczyć je bez kopiowania zawartości, zachować anulowanie, limity, BFS i DFS.
- Nie odczytywać reguł przez symlinki/reparse points, globalnej konfiguracji Git, .git/info/exclude ani indeksu Git. To filtrowanie ścieżek, nie lista plików śledzonych przez Git.
- Testy jednostkowe, integracyjne i porównanie z git check-ignore (jeśli dostępny), osobny benchmark bez/z regułami; weryfikacja natywna Linux i Windows przed deklaracją zakończenia.

## 9. Identyfikacja źródeł słów (words 0.1.1)

- API przekazuje ID najlepszego źródła i liczbę pozostałych różnych źródeł.
- Zachować priorytety; dla jednakowego priorytetu większa częstotliwość
  w pojedynczym źródle wygrywa, przy remisie najmniejszy ID (porządek Rust).
- Wykorzystywać istniejący indeks, bez ponownego odczytu dokumentów,
  dodatkowej trwałej mapy słowo–źródła i zmian rankingu.
- Enrichować wyłącznie końcowe wyniki po ograniczeniu ich liczby (np. 8).
  Klient odwzorowuje ID na nazwę i zapewnia aktualność rewizji.
- Zachować dotychczasowe API i brak zależności modułu od aplikacji.
- Testy priorytetu, częstotliwości, remisu, Unicode, rewizji i usuwania.
  Benchmark kosztu adnotacji vs dotychczasowe wyniki; Linux i Windows.
