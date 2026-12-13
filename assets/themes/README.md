# Temas

SYON trae seis conjuntos de temas, copiados de [gpui-kit](https://github.com/longbridge/gpui-kit/tree/main/themes)
(Apache-2.0):

| Archivo | Variantes | Origen |
|---------|-----------|--------|
| `rosa-pastel.json` | Rosa Pastel Light y Rosa Pastel Dark | SYON |
| `catppuccin.json` | Latte (claro), Frappe, Macchiato y Mocha (oscuros) | [Catppuccin](https://github.com/catppuccin/catppuccin), MIT |
| `gruvbox.json` | Gruvbox Light y Gruvbox Dark | [Gruvbox](https://github.com/morhetz/gruvbox), MIT |
| `tokyonight.json` | Tokyo Night, Tokyo Storm y Tokyo Moon (oscuros) | [Tokyo Night](https://github.com/folke/tokyonight.nvim), Apache-2.0 |

Se incrustan al compilar (ADR-0041) y se cargan en memoria (ADR-0048). La carpeta `themes`, junto a
`settings.toml`, es solo para los tuyos; uno con el mismo nombre de variante gana al incrustado. Para importar otro tema, se
copia su `.json` (formato de GPUI Kit, con una o varias variantes) a esa carpeta y aparece en Ajustes → Apariencia sin
reiniciar. El nombre de la variante es lo que se guarda en `[ui] theme` de `settings.toml`
([ADR-0044](../../docs/adr/0044-preferencias-de-la-interfaz-y-carpeta-de-temas.md)).
