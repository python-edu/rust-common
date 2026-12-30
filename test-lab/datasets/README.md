# Completion word data

- `scowl-en_US-words.txt`: 78,497 unique ASCII alphabetic entries extracted
  from the installed Hunspell en_US dictionary (SCOWL). Source:
  `/usr/share/hunspell/en_US.dic`, SHA-256
  829a043cf078d1e80e886289a13823454977f442a239a859d2133ea61944aa60.
  Keep bare alphabetic stems/entries, discard the first count line, strip
  slash flags, exclude non-alphabetic entries, deduplicate. Sort by FNV-1a
  64-bit hash of UTF-8 bytes, then spelling, to give all prefixes a stable
  sample rather than an alphabetical first-page bias.
  Derived file SHA-256:
  f02c8b45a2dfa5e2f15c7c170c0fe103583c738be71d921902edb134735c4c9a.
  See SCOWL-COPYRIGHT.txt for complete upstream notices copied from the
  installed package. The source is not an exhaustive inflected dictionary:
  no Hunspell affix expansion or linguistic validation is performed.
- `words-curated-pl-tech.txt`: original fixture list of common Polish and
  English words, inflected examples, programming keywords and identifiers.
  1,270 unique entries, SHA-256 fff7ebedafa07170af4e24ffcc313371c7445b0c6a3fd3dcf5f7e60b273e3cec. It is not a full Polish dictionary. The order prioritizes common examples
  for even the smallest test runs.

Both files are versioned, fixed and local. No downloads or local system
dictionary dependencies are needed at run time. Actual corpus sizes and
sources are logged. Large stress sizes beyond natural vocabulary use
explicit synthetic identifiers. No claim is made about linguistic accuracy
or frequency based on the dictionary: real occurrence counts are taken from
simulated source texts or actual opted-in project files.
