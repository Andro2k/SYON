# WT-0.9.0_36: editar recompensas, color y aviso de permisos

## Contexto

Tras WT-0.9.0_34 las listas de permisos no compilaban, no se explicaba por qué había que volver a autorizar y las
recompensas existentes no mostraban sus datos.

## Cambios por capa

- `syon-app`: `PlatformReward` informa descripción, color, texto del espectador y si es editable; `NewReward` lleva
  color; `RewardCatalog::update`.
- Kick y Twitch: tamaño de `DEFAULT_SCOPES`, `PATCH` de recompensas y, en Twitch, consulta de las que SYON puede editar.
- `syon-engine`: `missing_permissions` y `save_platform_reward`.
- `syon-ui`: aviso en Conexiones; en el formulario, datos editables con `ColorSelect`, volumen y escala en una fila y
  sin «Crear una nueva» al editar una asociación.

## Límites

- Twitch solo deja editar las recompensas creadas por la propia aplicación.
- Tras renombrar una recompensa hay que guardar la asociación, que la reconoce por el título.

## Verificación

El autor confirma que compila. No ejecutado: `clippy`, pruebas, `docs-check`, `arch-check`, `deny` ni `machete`.

Agente: Claude-C
