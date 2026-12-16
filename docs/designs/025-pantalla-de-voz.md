# Diseño 025: pantalla de Voz

- Estado: Aceptado
- Fecha: 2026-12-15
- Fase: F9

## Objetivo

Ordenar la pantalla de Voz ([diseño 016](016-interfaz-gpui-kit.md), motores del [diseño 022](022-voces-de-windows.md)): hoy
mezcla avisos, tiene un selector de motor pequeño y muestra las voces de dos maneras distintas.

## Decisiones

- **Interruptores:** los dos, «Activar voz» y «Usar comando !tts», en una sola tarjeta, uno al lado del otro.
- **Motor de voz:** una tarjeta grande por motor, con su nombre y su descripción, repartidas a lo ancho. La del motor
  puesto se marca con el color primario y una marca de verificación.
- **Un solo aviso:** va debajo del selector de motor y muestra solo el más importante: modelo no instalado
  (Supertonic), servicio experimental (Edge) o voz desactivada. La descripción de cada tarjeta ya no lleva avisos.
- **Voces iguales en los tres motores:** las del modelo, las de Windows y las de Edge usan la misma tarjeta, con el
  nombre, cómo suena y botones de solo icono (probar, usar, quitar o descargar, cada uno con su texto de ayuda). La
  voz elegida lleva el borde y la marca de verificación, y pierde el botón de usar.
- **Nombres:** las voces del modelo dejan de llamarse `F1` o `P07`: son «Femenina 1», «Masculina 5» o «Voz P07»; las de
  Windows y Edge conservan su nombre y muestran su idioma.
- **Descargar:** las voces del modelo que faltan siguen con filtros y descarga; las de Windows y Edge no los necesitan.

## Plan de parches

1. La vista y sus textos, con el icono de descargar.

Fuera de alcance: poner nombres propios a las voces, y buscar por idioma entre las de Edge.
