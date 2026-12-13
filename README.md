# Mira Libre 1.0.2

Editor de miras con perfiles por juego y superposición para Windows 11 x64.

[Descargar MiraLibre.exe](https://github.com/xZykzii/mira-libre/releases/latest/download/MiraLibre.exe) · [Versiones publicadas](https://github.com/xZykzii/mira-libre/releases)

## Uso

1. Abre **MiraLibre.exe**. El ejecutable portable incluye el runtime de .NET.
2. Selecciona **ROB RUN**, **Rust** o **Fortnite**. Para otro juego, pulsa **Agregar juego** y elige su archivo `.exe` en la pestaña **Juego**.
3. Pega un código de Valorant y pulsa **Importar código**. También puedes partir de Compacta, Punto o Amplia y cambiar color, contorno, punto y líneas.
4. En **Posición**, ajusta escala, opacidad y desplazamiento en píxeles. **Probar en escritorio** muestra la mira durante ocho segundos.
5. Marca **Mostrar en este juego** y abre el juego en modo ventana o ventana sin bordes. La mira aparece al enfocar el ejecutable del perfil. **Ctrl + Alt + F8** alterna la pausa mientras Mira Libre está abierta.
6. Pulsa la **X** para dejar Mira Libre funcionando en segundo plano. Haz clic en su icono junto al reloj para volver a abrirla o elige **Salir** en el menú del icono para cerrar la aplicación.
7. Marca **Iniciar con Windows** para que Mira Libre aparezca solo en la bandeja al entrar en tu sesión. Si mueves el ejecutable a otra carpeta, desmarca la opción y vuelve a marcarla desde esa copia.

Los perfiles se guardan en `%LOCALAPPDATA%\MiraLibre\perfiles.json`.

## Compatibilidad

Los códigos importan la forma estática de la mira principal de Valorant, incluidos los colores personalizados y las longitudes verticales independientes. Al copiar se genera un código para la mira principal. Los ajustes de posición son propios de Mira Libre. Las miras de apuntado y francotirador, la dispersión y los cambios al disparar quedan fuera de esta versión.

Mira Libre dibuja una ventana transparente de Windows sobre el área del juego y deja pasar el ratón. La pantalla completa exclusiva puede ocultarla. Los perfiles vienen desactivados y la compatibilidad en partida depende de cómo el juego compone su ventana y de las reglas que aplica. Facepunch documenta el permiso para miras de terceros en Rust. Para ROB RUN y Fortnite, consulta las condiciones antes de habilitar el perfil. [Facepunch](https://rust.facepunch.com/news/the-combat-update#crosshair) · [Kefir](https://kefirgames.helpshift.com/hc/en/14-rob-run/faq/1384-rob-run-ban-policy/?l=en) · [Epic Games](https://www.epicgames.com/help/c-34254770/c-40491939/will-i-be-banned-if-i-use-third-party-software-with-fortnite-a15028164)

Se probó la composición sobre una ventana de Windows, el paso del clic, el cambio de foco, el atajo, el importador y la persistencia. La superposición en partidas de los tres juegos queda pendiente de comprobación.

## Compilar

Ejecuta este comando de PowerShell desde el directorio del código con el SDK de .NET 10 instalado.

```powershell
dotnet publish .\MiraLibre.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=true -p:DebugType=None -o .\publish
```

[Riot documenta cómo exportar e importar códigos.](https://playvalorant.com/es-es/news/game-updates/valorant-patch-notes-4-05/)
