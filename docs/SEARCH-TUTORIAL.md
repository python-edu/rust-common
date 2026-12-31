# Wyszukiwanie od podstaw

Wspólny rozdział do wykorzystania w tutorialach Selio i Edutora po integracji
rust-common. Przykłady dotyczą silnika, nie obecnych skrótów klawiaturowych
ani opcjonalnych funkcji hosta. Aplikacje powinny pokazywać tylko dostępne
profile i tryby oraz używać tej samej wersji rozdziału.

## Zacznij od Smart

Wpisz fragment nazwy, np. `config`, zamiast całej nazwy. Nie musisz pamiętać
kolejności wszystkich słów: `config 19/` pomaga odnaleźć pliki config w
katalogu projektu kończącym się na 19. Spacja oznacza, że wszystkie człony
mają pasować. Spróbuj `foto` w katalogach: bliskie katalogi, takie jak
`07_foto`, są premiowane. Katalog sam nie będzie wynikiem wyszukiwania
plików. W plikach nazwa pliku jest ważniejsza od nazw folderów na jego ścieżce.

Nie pamiętasz całego numeru? `7 foto` znajduje m.in. `7_foto`, `07_foto`,
`17_foto`, `107_foto`, `117_foto` i `70_foto`. Pełny zapis numeru i
zera wiodące mogą poprawić kolejność, ale nie są wymagane. Wciąż muszą
pasować wszystkie człony.

## Znaki specjalne w Smart: kropka, gwiazdka i kotwice

Gwiazdka oznacza dowolny ciąg znaków (także pusty). Wzorzec z gwiazdką
obejmuje całą nazwę, chyba że podasz separator ścieżki. Kropka jest zwykłą
kropką, nie symbolem dowolnego znaku. Poniższe przykłady z małymi literami pasują niezależnie od wielkości liter.

| Wpisz | Co to znaczy | Przykłady |
|---|---|---|
| `.mov` | Zawiera dosłownie .mov (również w ścieżce) | film.mov, film.mov.bak |
| `*.mov` | Nazwa kończy się na .mov | film.mov, FILM.MOV |
| `.mov*` | Nazwa zaczyna się od .mov | .mov-config |
| `*.mov*` | Nazwa zawiera .mov w dowolnym miejscu | film.mov, film.mov.bak, .mov-config |
| `.mov$` | Nazwa kończy się na .mov | film.mov |
| `^config` | Nazwa zaczyna się od config | config.toml, config-local |
| `^13 wali` | Nazwa zaczyna się od 13, a drugi człon też pasuje | 13_walidacja.py, walidacja/13_raport.pdf |
| `config*.py` | Nazwa zaczyna się od config i kończy na .py | config_local.py |

Spróbuj `.tar` i `*.tar` na archive.tar oraz archive.tar.gz.
Pierwsze znajdzie oba, drugie tylko archive.tar. `.tar*` NIE znaczy
„dowolna nazwa z .tar” – aby to zrobić w nazwie, użyj `*.tar*`.

`^` odnosi się do początku wyszukiwanej nazwy (pliku lub katalogu),
`$` do jej końca. Sama ścieżka pozostaje dostępna do dopasowywania innych
członów. Zmiana trybu z Smart na Regex zmienia znaczenie składni.

## Skróty i literówki

Smart potrafi znaleźć Visual Studio Code po `vsc` lub FileReader po `fr`.
Zwykły człon zapytania z literówką, np. `hanower` zamiast Hanover, może znaleźć
poprawną nazwę. Inne przykłady: `pyhton` → python, `confg` → config.
Dokładne trafienia mają pierwszeństwo. Tolerancja zależy od długości słowa i wybranej jakości, nie od samego rozmiaru zbioru; nie stosuje się do kotwic, globów ani Regex. Możesz połączyć
kilka członów, np. `4 walixd` → `04_walidacja` oraz `hanow 14` →
`2014_Hanover`. Korekcja może dotyczyć początku słowa, nie tylko całego słowa.

Smart domyślnie rozpoznaje też pisownię bez znaków diakrytycznych,
np. `lodz` → Łódź i `json datą` → data.json. Oryginalny zapis ma
pierwszeństwo. Można to wyłączyć przez `ignore_diacritics = false` w TOML.

Tryb Typo porównuje słowa i ich początki z ograniczoną liczbą błędów.
Można w nim wpisać kilka zwykłych słów. W Smart każdy zwykły człon może
korzystać z korekcji, ale wszystkie warunki muszą być spełnione.

## Kiedy zmienić tryb?

| Tryb | Zastosowanie |
|---|---|
| Smart | Najlepszy punkt wyjścia – łączy metody i ranking zależny od profilu |
| Exact | Cały kandydat odpowiada zapytaniu |
| Prefix | Kandydat zaczyna się od zapytania |
| Substring | Kandydat zawiera dokładny fragment |
| Terms | Wyszukiwanie wszystkich członów |
| Fuzzy | Brakuje części znaków, ale pamiętasz ich kolejność |
| Typo | Pomyłka w znaku, brak znaku, nadmiar lub zamiana sąsiednich znaków |
| Regex | Zaawansowane wzorce Rust regex na całym kandydacie, np. `\.(py|md)$` |

W Regex dosłowną kropkę zapisuje się `\.`, a gwiazdka powtarza poprzedni
element. Nie kopiuj wzorców glob do Regex: `*.py` nie jest poprawnym regexem.


## Regex w Smart: jeden prefiks r:

Kiedy Smart nie znajduje tego, czego szukasz, możesz użyć klasycznego
wyrażenia regularnego. Wpisz `r:` bezpośrednio przed wzorcem.
Nie potrzeba zamykającego apostrofu ani zmiany trybu.

Regex działa na całym tekście kandydata, niezależnie od profilu.
W przypadku plików i katalogów jest to ścieżka względna względem
wybranego katalogu. W przypadku polecenia, aplikacji lub słowa jest to
po prostu tekst danego kandydata. Nie ma dodatkowego prefiksu path:.

| Zapytanie | Znaczenie |
|---|---|
| `r:^13` | Kandydat zaczyna się od 13 |
| `r:^07_foto/` | Elementy wewnątrz folderu 07_foto |
| `r:^\d{2} Adam` | Regex oraz zwykłe dopasowanie Smart dla Adam |
| `r:^\d{2} r:\d{4}` | Oba wyrażenia muszą pasować |
| `*.pdf r:\d{4}` | PDF, którego ścieżka zawiera cztery kolejne cyfry |
| `r:"Adam Kowalski"` | Wyrażenie zawierające dosłowną spację |

Alternatywy Regex: `r:(^|/)13` dopasowuje 13 na początku elementu
ścieżki z separatorem /, a `r:\.(jpg|png)$` rozpoznaje oba rozszerzenia.

Spacja oddziela człony. Jeśli ma należeć do Regex, umieść wzorzec w
podwójnych cudzysłowach. Regex respektuje ustawienie wielkości liter; w razie potrzeby możesz
użyć np. `(?-i:Adam)` dla dopasowania z uwzględnieniem wielkości liter.
Każdy warunek Regex jest ścisły: nie działa w nim
fuzzy, ignorowanie akcentów ani korekcja literówek. Zwykłe człony zachowują
zasady Smart. Jeśli wszystkie człony są Regex, ranking odpowiada trybowi
Regex (bez premiowania bliskości).

Pamiętaj: domyślne pomijanie katalogów technicznych, np. .git, działa przed
wyszukiwaniem. Aby znaleźć wykluczone katalogi, najpierw zmień konfigurację
skanowania; ani Smart, ani Regex nie przeszukuje pominiętych wpisów.


## Wielkość liter (Adaptive Case)

Domyślnie wielkość liter nie odrzuca poprawnych wyników: `foto`,
`Foto`, `foTo` i `FOTO` odnajdą obie pisownie. Pasująca pisownia
jest preferowana. Wynik zawsze zachowuje oryginalną nazwę lub słowo;
edytor wstawia podpowiedź dopiero po jej zaakceptowaniu.

W TOML: `case = "adaptive"` (domyślnie), `"smart"` (wielka litera
włącza ścisłe rozróżnianie), `"sensitive"` (zawsze rozróżniaj) lub
`"insensitive"` (bez preferencji wielkości liter). Każdy jawny regex
zachowuje własną regułę Smart Case; np. `r:^Foto$` nie dopasuje
`foto`, a `r:(?i)^Foto$` dopasuje. Zwykłe słowa obok regexu
nie dziedziczą jego ograniczenia.

`*.py` i `.py$` szukają końcówki nazwy, a `.py` także fragmentów
ścieżki i nazw takich jak `main.py.bak`. Wyniki poza limitem widoku
pozostają uwzględnione w liczbie wszystkich dopasowań. Laboratorium
pokazuje osobno liczbę trafień i liczbę dostępnych w przewijanej liście.


Przy wzorcu zapisanym małymi literami zgodność wielkości liter rozstrzyga
dopiero remis po ocenie trafności i kontekstu: np. `search` może
preferować krótsze `SearchQuery` przed `search_files_impl_0`.
Jawne wielkie litery są silniejszą wskazówką rankingu, nie filtrem.

## Separatory i liczba wyników

- `myshare`, `my_share` i `my-share` mogą odnaleźć tę samą nazwę w Smart.
- Ścisłe wzorce (glob, kotwice i Regex) zachowują własne znaczenie separatorów.
- Limit listy nie zmienia całkowitej liczby trafień. Jeśli aplikacja umożliwia strony, użyj następnej strony.

## Literówki w nazwach plików

Smart może znaleźć `numpy.html` po wpisaniu `nummpy.html`.
Korygowana jest nazwa przed kropką, nie dosłowny fragment `.html`.
Może więc również znaleźć `numpy.html.bak`. Wzorzec `*.html`
lub `.html$` wymaga natomiast końcówki nazwy. Jawny regex
`r:...` zawsze zachowuje własną składnię.

Smart ostrożnie podchodzi do dwóch literówek w słowie, żeby nie
zalewać wyników przypadkowymi nazwami. Gdy potrzebujesz szerszej
korekty, wybierz jawny tryb Typo.

## Ukrywanie plików z .gitignore

W aplikacji, która włączyła tę opcję, przeszukiwanie projektu pomija
ścieżki opisane w .gitignore. Na przykład:

```gitignore
*.log
!important.log
generated/
/local.txt
```

- *.log pomija pliki log; important.log będzie widoczny, o ile nie jest
  w pominiętym katalogu ani odrzucony przez inny filtr.
- generated/ pomija cały katalog z zawartością.
- /local.txt dotyczy tylko katalogu zawierającego dany plik .gitignore.
- Plik .gitignore w podkatalogu może zmienić reguły dla jego zawartości.
- Aby zobaczyć także ignorowane pliki, wyłącz respektowanie .gitignore
  w aplikacji (respect_gitignore = false). Inne filtry nadal obowiązują.
- To nie jest to samo co lista plików śledzonych przez Git.

## Źródła podpowiedzi słów

Jeżeli aplikacja wyświetla źródło podpowiedzi, może pokazać nazwę
najlepszego dokumentu lub słownika oraz liczbę innych źródeł, np.
`main.py +2` (słowo występuje także w dwóch innych źródłach).

- Najpierw bieżący dokument, potem otwarte bufory, pliki projektu i słowniki.
- W tej samej grupie wygrywa źródło z większą liczbą wystąpień słowa.
- Przy remisie wybór jest stały. Jest to informacja o źródle podpowiedzi,
  a nie zmiana kolejności wyników wyszukiwania.
- Konkretna prezentacja zależy od aplikacji.
