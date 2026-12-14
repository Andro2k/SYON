# syon-update-github

Adaptador de `UpdateSource` (`syon-app`) sobre la API de GitHub Releases
([ADR-0050](../../docs/adr/0050-instalador-inno-setup-y-actualizador-propio.md)). Solo pregunta cuál es la última versión publicada:
no descarga ni instala nada. Los borradores y las versiones preliminares no cuentan.
