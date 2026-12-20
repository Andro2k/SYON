# Importar de MiniKick: el grupo y el botón de Ajustes, y el diálogo que se abre con el respaldo (diseño 030).
import-group = Importar de MiniKick
import-item-title = Respaldo de MiniKick
import-item-description = Elige el archivo JSON; se abre una ventana donde ves qué entra antes de importar.
import-dialog-title = Importar de MiniKick
import-group-description = Trae recompensas, comandos y temporizadores desde un respaldo JSON de MiniKick. Antes de escribir nada ves qué se añade, qué se sustituye y qué se omite, y SYON guarda una copia de settings.toml.
import-choose = Elegir respaldo…
import-reading = Leyendo el respaldo…
import-working = Trabajando…
import-source = Respaldo de MiniKick { $version }
import-source-unknown = Respaldo de MiniKick
import-file = Archivo: { $name }

import-category-rewards = Recompensas
import-category-commands = Comandos
import-category-builtins = Comandos integrados
import-category-timers = Temporizadores
import-tally = { $added } nuevos, { $replaced } sustituidos, { $skipped } omitidos (el respaldo trae { $total })
import-tally-done = { $added } nuevos, { $replaced } sustituidos, { $skipped } omitidos

import-replace = Sustituir lo que ya existe con la misma clave
import-replace-hint = Sin marcar, lo que ya existe se conserva y lo repetido se omite.
import-missing-media = { $missing } de { $total } recompensas apuntan a un archivo que no existe en este equipo: se importan igual, pero no sonarán hasta corregir la ruta en Recompensas.

import-issues-title = Del respaldo no entran
import-issues-more = … y { $count } más
import-issue-line = { $category } «{ $item }»: { $reason }
import-issue-no-equivalent = no tiene equivalente en SYON
import-issue-invalid-pattern = el patrón no sirve en SYON: { $detail }
import-issue-repeated = repite a otro del respaldo

import-left-out-title = No se importa
import-left-settings = { $count } ajustes: cada persona los configura en SYON
import-left-widgets = { $count } widgets: cada persona los configura en SYON
import-left-playlists = { $count } listas de reproducción: cada persona las crea en SYON
import-left-alerts = { $count } alertas de seguimiento: SYON no lleva esos overlays
import-left-spam-filters = { $count } filtros de spam con castigo: SYON no tiene equivalente
import-left-schedules = { $count } programaciones de título y categoría: SYON no tiene equivalente
import-left-webhooks = { $count } webhooks: sus direcciones van cifradas para la cuenta de Windows que exportó; vuelve a escribirlas en Conexiones

import-notes-title = Avisos
import-nothing = Con esta selección no cambiaría nada.
import-apply = Importar
import-cancel = Cancelar
import-done-title = Importación terminada
import-done-backup = Copia de los ajustes anteriores: { $path }
import-done-reload-failed = Se importó, pero no se pudieron aplicar los cambios al momento: { $error }. Cierra SYON y vuelve a abrirlo.
import-close = Cerrar
