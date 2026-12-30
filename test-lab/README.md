# Laboratorium wyszukiwania

Narzędzie do testowania prawdziwego rdzenia Rust Common bez Selio i Edutora.

- `just lab` — uruchamia okno. Zamknij systemowym przyciskiem zamknięcia.
- Wybierz kategorię, tryb, rozmiar lub prawdziwy korzeń. Wpisz wzorzec.
- Dane stałe obejmują m.in. pliki, katalogi, aplikacje, komendy, słowa, symbole, tekst i rozszerzenia.
- Prawdziwe pliki/katalogi: skan nazw, bez otwierania ich treści.
- Słowa projektu: wybierz jawnie jego katalog; laboratorium czyta ograniczone teksty z projektu.
- Podświetlenie pokazuje dowód dopasowania, licznik obejmuje wszystkie wyniki; możesz przechodzić do następnej strony.
- fzf/fd są porównywane automatycznie, jeśli są dostępne; nie są zależnością rdzenia.

## Raporty

- Automatyczny plik JSONL w Pobrane / Downloads. Ścieżka widoczna w narzędziu.
- `just lab-auto` — stałe scenariusze bez GUI.
- `just lab-home` — odtworzenie prywatnego manifestu z Pobrane / Downloads.
- `just lab-home-fast` — bez native CLI.
- Raport może zawierać prywatne nazwy, zapytania i fragmenty ścieżek; przed udostępnieniem sprawdź jego treść. Nic nie jest wysyłane automatycznie.

[Szczegóły testów](../BENCHMARKS.md) · [Pochodzenie słownika](datasets/README.md) · [Tutorial](../docs/SEARCH-TUTORIAL.md)
