# syon-platform-youtube

Lee el chat de un directo de YouTube como invitado, sin cuenta ni clave
([ADR-0060](../../docs/adr/0060-lectura-del-chat-de-youtube.md)). Solo lectura.

Probar contra un directo:

```bash
cargo run -p syon-platform-youtube --example leer_chat -- "https://www.youtube.com/watch?v=ID"
cargo run -p syon-platform-youtube --example leer_chat -- "@usuario"
```
