# WT-0.4.2_08: `redact` y los secretos entre comillas (P15)

## Contexto

La revisión cruzada de los conectores (WT-0.4.2_07) anotó como P15 que `redact` cortaba el valor de una clave
secreta en la primera comilla, espacio o separador. Se confirmó con pruebas antes de corregir: en
`{"access_token":"ab\"cd-secreto"}` quedaba a la vista `cd-secreto`, y en `token="abc def` quedaba ` def`.
Al probar casos límite apareció otro del mismo tipo: `Authorization: Basic <credencial>` ocultaba solo `Basic`.

## Cambios

- `syon-engine/src/redact.rs`:
  - Un valor que abre una comilla (`"`, `'` o la comilla escapada `\"` de un JSON dentro de otro texto) se
    oculta hasta la que lo cierra, aunque lleve espacios, comas, llaves o comillas escapadas. Si la comilla no
    se cierra, se oculta hasta el final de la línea: ocultar de más es mejor que dejar parte del secreto. Un
    valor vacío entre comillas no se toca. Sin comillas, el valor sigue acabando en el mismo separador de antes.
  - Tras `authorization` se oculta también la credencial de un esquema distinto de `Bearer`, por ejemplo
    `Basic`.
- `docs/adr/0006-registro-de-diagnostico.md`: describe las dos reglas nuevas.

## Parches

- `0001-docs-estado-tomar-P15-y-anotar-el-frente-de-redacci-.patch`
- `0002-fix-engine-ocultar-el-valor-entero-de-un-secreto-ent.patch`
- `0003-docs-walkthrough-cerrar-P15-la-redacci-n-de-secretos.patch`

## Archivos afectados

- `crates/syon-engine/src/redact.rs`
- `docs/adr/0006-registro-de-diagnostico.md`, `docs/estado.md` y este walkthrough

## Verificación

- Las pruebas nuevas (`oculta_el_valor_entero_entre_comillas_con_escapes_espacios_y_separadores`,
  `una_comilla_sin_cierre_oculta_hasta_el_final_de_la_linea`, `un_valor_vacio_entre_comillas_no_se_toca` y
  `oculta_el_esquema_y_la_credencial_de_una_cabecera_que_no_es_bearer`) se escribieron antes del arreglo: las dos
  primeras fallaron con el código anterior y mostraron la fuga. Las 17 de redacción que ya había siguen pasando.
- Una prueba desechable, retirada, comprobó que ni las comillas sin cerrar ni los caracteres no ASCII después
  de una barra invertida provocan un pánico al cortar el texto.
- `./validar.sh` más `cargo deny` y `cargo machete` sobre un clon limpio de `origin/master` con los parches
  aplicados con `git am` sin `-3` y su propio `target`. Solo en Linux.

## Riesgos conocidos

- Sigue siendo una red de seguridad que reconoce secretos por el nombre de su clave: un valor suelto sin clave no
  se detecta, y un secreto sin comillas con espacios (`password=mi clave`) se corta en el primer espacio, porque
  sin comillas no hay forma de saber dónde acaba.
- Una comilla escapada dos niveles (`\\\"`) dentro de un valor abierto con `\"` cerraría el valor antes de
  tiempo; no se contempla ese anidamiento.
