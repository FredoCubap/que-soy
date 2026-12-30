# que-soy

Aventura de terminal donde la interfaz es la mente. Por ahora es una prueba jugable:
una habitación de noche, tres niveles de ruido y una puerta que abre la pantalla.

## Jugar

    cargo run --release -p game

Necesita una terminal de 80x24 o más.

| Tecla | Qué hace |
|---|---|
| Cualquiera | Empezar, desde el título |
| `A` | Abrir la puerta |
| `S` | Contestar callándote |
| `D` | Contestar de verdad |
| `0` a `3` | Fijar el ruido a mano, para probar |
| `G` | Ruido suave |
| `Tab` | Abrir o cerrar la terminal lateral |
| `R` | Reiniciar |
| `Q` / `Esc` | Salir |

El ojo sigue al mouse. Para seleccionar texto en la terminal mientras se juega, mantén `Shift`.

Con el ojo fuera, `raw` en la terminal lateral pone un kick a 180. **Suena**: baja el volumen antes.
El tema se sintetiza en el propio juego y se oye con `pw-play`, `paplay` o `aplay`.

## Textos

Se editan en `assets/text`, y cada archivo explica su formato arriba:

- `thoughts.txt`: pensamientos que cruzan la pantalla, con el nivel de ruido desde el que aparecen.
- `conversation.txt`: mensajes que llegan y las dos formas de contestarlos.
- `mind.txt`: cientos de comandos y frases que contesta esa terminal cuando el ojo está fuera.
- `shell.txt`: lo que contesta la terminal lateral. Tampoco ejecuta nada.
- `terminal.txt`: lo que alguien teclea bajo el ojo, y en qué se tuerce. No se ejecuta nada.

`cargo test` avisa si una línea está mal escrita.

## Arte

    cargo run -p ascii-convert -- entrada.svg salida.txt 80 20

Acepta SVG, PNG y JPG. `assets/build.sh` regenera todo desde `assets/svg` y **pisa los retoques
hechos a mano** en esos `.txt`. `friend.txt` está hecho a mano y el script no lo toca.
El arte se incrusta al compilar: después de cambiarlo hay que volver a compilar.
