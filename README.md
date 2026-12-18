# Mira Libre 2.0

Editor de miras con perfiles por juego y superposición para Windows 11 x64. Está escrito en Rust y se distribuye como un ejecutable portable.

## Usar

1. Abre **MiraLibre.exe**. Selecciona **ROB RUN**, **Rust** o **Fortnite**. Para configurar otro juego, pulsa **Agregar juego** y elige su archivo .exe en la pestaña **Juego**.
2. Elige **Compacta**, **Punto** o **Amplia**, o importa un código de Valorant. En **Forma** puedes editar el color, el contorno, el punto y las líneas.
3. En **Posición**, ajusta la escala, la opacidad y el desplazamiento en píxeles. **Probar en escritorio** muestra la mira durante ocho segundos.
4. Marca **Mostrar en este juego** y abre el juego en modo ventana o ventana sin bordes. La mira aparece cuando el ejecutable del perfil está en primer plano. Usa **Ctrl + Alt + F8** para pausar o reanudar.
5. Pulsa la **X** para ocultar el editor. Un clic en el icono de la bandeja lo vuelve a abrir. El botón **Salir** o la opción **Salir** de la bandeja cierran la aplicación.

## Migrar desde la versión 1

Cierra la aplicación anterior con **Salir** en la bandeja y luego abre la compilación nueva. Ambas versiones usan el mismo archivo de perfiles.

```text
%LOCALAPPDATA%\MiraLibre\perfiles.json
```

Si ya tenías activado **Iniciar con Windows**, desmarca la opción y vuelve a marcarla desde la nueva copia. Así Windows iniciará ese ejecutable en la bandeja al entrar en tu sesión. Haz lo mismo si mueves el archivo a otra carpeta.

## Compatibilidad

Los códigos representan la forma estática de la mira principal de Valorant. El formato admite colores personalizados y longitudes verticales independientes. La escala y los desplazamientos se guardan en el perfil de Mira Libre.

La mira se dibuja en una ventana transparente de Windows que deja pasar los clics. En pantalla completa exclusiva el juego puede ocultarla. [Ventanas por capas de Win32](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows)

## Compilar y probar

Usa el toolchain de Rust para Windows MSVC con Visual Studio Build Tools y Windows SDK.

```powershell
cargo test --locked --target x86_64-pc-windows-msvc
cargo build --release --locked --target x86_64-pc-windows-msvc
```

La compilación de lanzamiento queda en target\x86_64-pc-windows-msvc\release\MiraLibre.exe. La configuración de Cargo enlaza el runtime de C de forma estática.
