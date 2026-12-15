# POSTAL 2 Reimplemented en Android

Port Android de Postal 2 Reimplemented. El escritorio no cambia: los cambios son solo bajo `crates/p2-android/`, `android/`, `crates/p2touch/`, `.github/workflows/android.yml`, y dos ajustes en código compartido (ver abajo).

## Cómo funciona
- `crates/p2-android/`: cdylib `libpostal2.so` (NativeActivity). Mismo arranque que la ventana de escritorio, sin la división en DLL. Reutiliza `launcher.rs`, `window.rs` e `input.rs` de p2-game por `#[path]`.
- `crates/p2-android/src/touch.rs`: controles táctiles. Traduce los dedos a las mismas teclas que usa el escritorio, así que los bindings del juego deciden la acción. Usa `p2touch` para el diseño y el hit test.
- `android/`: la app importa el ZIP de datos del juego y lanza el juego. `game_root.txt` indica la carpeta.
- `.github/workflows/android.yml`: compila arm64 con cargo-ndk y genera el APK.

## Actualizar la app sin borrarla
- `android/app/debug.keystore`: firma fija de depuración, en el repo. Todas las compilaciones se firman igual.
- `versionCode` = número de ejecución de GitHub Actions, así cada build es mayor que el anterior.
- Instala el APK nuevo encima del anterior. Los datos importados (ZIP) se conservan.
- Primera vez: la APK anterior se firmó con otra clave, así que hay que desinstalarla una vez (se pierden los datos importados; hay que volver a elegir el ZIP).

## Icono
- `android/app/src/main/res/mipmap-*/ic_launcher.png`: icono nuevo (p2.jpeg) en todas las densidades, sin bordes blancos.

## Cambios en código compartido
- `crates/p2-host/src/game_dir.rs`: en Android, la carpeta del juego es la importada. Solo afecta a `target_os = "android"`.
- `crates/p2-host/Cargo.toml` y `src/game_dir_form.rs`: `rfd` solo para escritorio (sin backend en Android).
- `crates/p2-game/src/input.rs`: `read_player_input` pasa a `pub(crate)` para ordenar el input táctil después del teclado/ratón. Sin cambio de comportamiento.

## Supuestos y pendientes (sin compilar ni probar)
1. Compilar `p2-android` para `aarch64-linux-android`. Regenerar `Cargo.lock` (el workflow no usa `--locked`).
2. Verificar la API de `Touches` de Bevy 0.20 (`iter_just_pressed`, `previous_position`) al compilar.
3. Teclas de cada control: son los valores por defecto habituales (WASD, Espacio, LeftMouse/RightMouse, etc.). Hay que confirmarlos o leer los bindings reales con `BINDING2KEYSTR`.
4. `rfd` (selector de carpeta) no tiene backend para Android: ya va solo en escritorio y el botón Browse se oculta en Android. `steamlocate` compila en Android con su implementación de respaldo; `install::detect()` no encuentra nada, lo cual hay que confirmar en ejecución.
5. La pantalla de lanzamiento de escritorio: hay que comprobar que se puede saltar al arrancar en el móvil.
6. Diseño del overlay: usa el diseño por defecto de `p2touch`, sin editor. Los iconos todavía no se dibujan (solo círculos con texto).
7. Ultrawide (`projection_aspect`) no conectado a la cámara.
8. Pruebas en dispositivo (GPU Mali con Vulkan).
