# ADR-0058: firmar `SHA256SUMS` en GitHub Actions

- Estado: Aceptada
- Fecha: 2026-12-19

## Contexto

El [diseño 020](../designs/020-distribucion.md) (D4) y el [ADR-0054](0054-firma-de-actualizaciones-con-minisign-verify.md)
dejaron la firma minisign de `SHA256SUMS` como un paso manual en el equipo del autor: así la clave secreta no estaba en
GitHub y entrar en la cuenta no bastaba para publicar una versión que el actualizador aceptara. El autor es la única
persona con acceso al repositorio y quiere que publicar no dependa de acordarse de firmar.

## Decisión

El trabajo `publicar` de `release.yml` firma `SHA256SUMS` con `minisign` (paquete de Ubuntu), comprueba la firma con la
clave pública que ya lleva `syon-update-github` y que el instalador cuadra con las huellas, y crea el release en borrador
con `SHA256SUMS.minisig` adjunto. La clave y su contraseña son los secretos `MINISIGN_SECRET_KEY` y `MINISIGN_PASSWORD` del
entorno `release`. Publicar sigue siendo manual: el borrador no sale hasta que el autor pulsa **Publish release**.

Se usa la misma clave de siempre: la pública está dentro de las versiones ya instaladas y con otra clave rechazarían
las actualizaciones. Sin el secreto, el workflow avisa y deja el borrador sin firma, y se firma a mano como antes.

## Alternativas consideradas

- Mantener la clave solo en el equipo del autor y automatizar el paso con un comando `cargo xtask sign-release`: conserva la
  garantía de D4, pero sigue haciendo falta acordarse y tener el equipo a mano.
- Una clave nueva solo para Actions: las instalaciones existentes no la conocen y rechazarían las actualizaciones.

## Consecuencias

- La clave secreta está en GitHub: quien tenga permisos de administrador en el repositorio, o logre ejecutar el workflow
  en `master`, puede firmar. Se mitiga con el entorno `release` (se puede exigir aprobación antes de firmar), con que
  `release.yml` solo publica desde `master` y con que el release sale siempre en borrador.
- Si el repositorio llega a tener más gente con acceso, hay que volver a valorar esta decisión.
- Cambiar la clave sigue obligando a publicar una versión nueva que habrá que instalar a mano.
- Con `minisign` 0.11 (el de Ubuntu 24.04, el mismo del ejecutor) se comprobó que firma leyendo la contraseña por la entrada
  estándar, con la clave cifrada y sin cifrar, que la firma verifica con la clave pública y que un `SHA256SUMS` alterado falla.
  Falta el primer release real con los secretos puestos (P133).
