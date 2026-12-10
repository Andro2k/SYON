# WT-0.9.0_33: formulario de asociación de recompensas

## Contexto

El autor pidió elegir la recompensa de un menú de la plataforma, usar controles numéricos y quitar la duración.

## Cambios (`syon-ui` y textos)

- `Select` con las recompensas de la plataforma elegida y botón para volver a pedirlas. Si la plataforma no responde,
  se muestra el motivo y un campo para escribir el título.
- Volumen con `Slider`; escala, X e Y con `NumberInput`; posición aleatoria con `Switch`.
- Sin campo de duración: al editar se conserva la guardada (`DurationChange::Keep`).

## Pendiente

Crear la recompensa en la plataforma (P92).

## Verificación

`rustfmt --check` (1.97). No ejecutado: compilación, `clippy` y pruebas.

Agente: Claude-C
