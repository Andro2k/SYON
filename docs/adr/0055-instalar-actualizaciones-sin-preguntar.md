# ADR-0055: instalar actualizaciones sin preguntar, si el usuario lo activa

- Estado: Aceptada
- Fecha: 2026-12-17

## Contexto

El [diseño 020](../designs/020-distribucion.md) (D3) decidió que instalar una versión siempre exige una acción del
usuario. El autor pidió poder activar la instalación automática, como en otros clientes.

## Decisión

Se añade el ajuste `[ui] auto_install_updates`, **desactivado por defecto**. Con él y `check_updates` activos, la
búsqueda del arranque instala sin preguntar. Solo en Windows y solo al abrir SYON, para no cerrarlo durante un directo.
La firma se verifica igual que siempre ([ADR-0054](0054-firma-de-actualizaciones-con-minisign-verify.md)).

## Alternativas consideradas

- Mantener siempre la confirmación: más seguro, pero el autor lo quiere opcional.
- Instalar también durante la sesión: puede cortar un directo.

## Consecuencias

- Una versión defectuosa se instala sola en quien lo active; retirar el release no la quita de quien ya actualizó.
- La pantalla de ajustes explica qué pasa al activarlo.
