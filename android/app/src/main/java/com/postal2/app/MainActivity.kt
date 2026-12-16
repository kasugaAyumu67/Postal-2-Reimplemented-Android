package com.postal2.app

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Intent
import android.os.Build
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.CheckBox
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import java.io.File
import java.util.Date
import java.util.Locale
import java.io.FilterInputStream
import java.io.InputStream
import java.util.zip.ZipInputStream
import kotlin.concurrent.thread

/// Pantalla de inicio: elegir el ZIP con los datos de tu copia de POSTAL 2 y jugar.
/// El ZIP se extrae en el almacenamiento privado de la app y se busca la carpeta que contiene
/// System/, Maps/ y Textures/. Nada del juego viene incluido en la app.
class MainActivity : ComponentActivity() {

    private lateinit var status: TextView
    private lateinit var progress: ProgressBar
    private lateinit var progressText: TextView
    private lateinit var playButton: Button
    private lateinit var pickButton: Button
    private lateinit var skipCheck: CheckBox

    private val pickZip = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) importZip(uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        status = TextView(this).apply {
            textSize = 16f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
        }
        progress = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000
            progress = 0
            visibility = View.GONE
        }
        progressText = TextView(this).apply {
            textSize = 14f
            setTextColor(Color.LTGRAY)
            gravity = Gravity.CENTER
            visibility = View.GONE
        }
        skipCheck = CheckBox(this).apply {
            text = "Omitir expansiones y caché (ahorra espacio)"
            setTextColor(Color.WHITE)
            isChecked = true
        }
        pickButton = Button(this).apply {
            text = "Elegir ZIP de datos de POSTAL 2"
            setOnClickListener {
                pickZip.launch(arrayOf("application/zip", "application/x-zip-compressed", "application/octet-stream"))
            }
        }
        playButton = Button(this).apply {
            text = "Jugar"
            setOnClickListener {
                startActivity(Intent(this@MainActivity, GameActivity::class.java))
            }
        }
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setBackgroundColor(Color.BLACK)
            setPadding(64, 64, 64, 64)
            addView(status)
            addView(progress)
            addView(progressText)
            addView(skipCheck)
            addView(pickButton)
            addView(playButton)
        }
        setContentView(root)
        recordPreviousExits()
        refresh()
    }

    /// Un crash nativo (GPU, segfault) salta el hook de pánico de Rust, así que no deja nada en
    /// diagnostics.txt. Android sí guarda el motivo de cada salida del proceso y, para los crashes
    /// nativos, el stack trace. Al abrir la app se copian a `last_exit.txt`, en la carpeta de la app
    /// del almacenamiento, que se ve desde el gestor de archivos (sin adb).
    private fun recordPreviousExits() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        val am = getSystemService(ActivityManager::class.java) ?: return
        val prefs = getSharedPreferences("exits", MODE_PRIVATE)
        val seen = prefs.getLong("last_ts", 0L)
        val fresh = am.getHistoricalProcessExitReasons(packageName, 0, 8).filter { it.timestamp > seen }
        if (fresh.isEmpty()) return
        val text = buildString {
            for (exit in fresh.sortedBy { it.timestamp }) {
                append("== ${Date(exit.timestamp)} motivo=${reasonName(exit.reason)} (${exit.reason}) estado=${exit.status}\n")
                append("descripción: ${exit.description}\n")
                exit.traceInputStream?.use { input ->
                    // Los tombstones nativos pueden ser grandes; con 2 MB sobra para el trace de los hilos.
                    val bytes = input.readNBytes(2 * 1024 * 1024)
                    append(String(bytes, Charsets.UTF_8))
                    append("\n")
                }
                append("\n")
            }
        }
        val dir = getExternalFilesDir(null) ?: filesDir
        runCatching { File(dir, "last_exit.txt").writeText(text) }
        prefs.edit().putLong("last_ts", fresh.maxOf { it.timestamp }).apply()
    }

    private fun reasonName(reason: Int): String = when (reason) {
        ApplicationExitInfo.REASON_CRASH -> "crash (Java)"
        ApplicationExitInfo.REASON_CRASH_NATIVE -> "crash nativo"
        ApplicationExitInfo.REASON_ANR -> "ANR"
        ApplicationExitInfo.REASON_LOW_MEMORY -> "memoria baja"
        ApplicationExitInfo.REASON_EXIT_SELF -> "salida normal"
        ApplicationExitInfo.REASON_USER_REQUESTED -> "cerrada por el usuario"
        ApplicationExitInfo.REASON_OTHER -> "otro"
        else -> "código $reason"
    }

    private fun gameRootFile() = File(filesDir, "game_root.txt")
    private fun extractDir() = File(filesDir, "postal2")

    /// Carpeta del juego guardada por la última importación, o null si no hay datos válidos.
    private fun currentGameRoot(): File? = runCatching {
        val f = gameRootFile()
        if (f.isFile) File(f.readText().trim()).takeIf { isUsableGameRoot(it) } else null
    }.getOrNull()

    /// Hijo de `dir` llamado `name`, sin distinguir mayúsculas. Los datos se hicieron en Windows
    /// (`engine.u`, `maps\`), y Android sí distingue.
    private fun child(dir: File, name: String): File? =
        File(dir, name).takeIf { it.exists() } ?: dir.listFiles()?.firstOrNull { it.name.equals(name, ignoreCase = true) }

    /// Mismos archivos que exige `p2-host` (install::validate), con los nombres sin distinguir mayúsculas.
    private fun isUsableGameRoot(root: File): Boolean {
        if (!root.isDirectory) return false
        val system = child(root, "System")?.takeIf { it.isDirectory } ?: return false
        return child(system, "Core.u")?.isFile == true &&
            child(system, "Engine.u")?.isFile == true &&
            (child(system, "Postal2.ini")?.isFile == true || child(system, "Default.ini")?.isFile == true) &&
            child(root, "Maps")?.isDirectory == true
    }

    /// Algunas rutas del motor en Rust siguen usando nombres exactos (`System`, `Maps`, `Postal2.ini`).
    /// Tras extraer, esos nombres se renombran a su forma canónica para que todo encaje.
    private fun canonicalizeNames(root: File) {
        renameToCanonical(root, listOf("System", "Maps"))
        val system = child(root, "System") ?: return
        renameToCanonical(system, listOf("Core.u", "Engine.u", "Postal2.ini", "Default.ini", "Version.ini"))
    }

    private fun renameToCanonical(dir: File, names: List<String>) {
        for (name in names) {
            if (File(dir, name).exists()) continue
            val found = dir.listFiles()?.firstOrNull { it.name.equals(name, ignoreCase = true) } ?: continue
            found.renameTo(File(dir, name))
        }
    }

    private fun refresh(message: String? = null) {
        val root = currentGameRoot()
        val ready = root != null
        // Muestra la ruta real y cuántas entradas hay, para comprobar los datos sin adb.
        val detail = if (root != null) "\nRuta: ${root.absolutePath}\nEntradas: ${root.list()?.size ?: 0}" else ""
        status.text = (message ?: if (ready) "Datos listos." else "Sin datos. Elige el ZIP con tu copia del juego.") + detail
        playButton.isEnabled = ready
    }

    /// Muestra u oculta la barra de progreso y bloquea los botones mientras se extrae.
    private fun setBusy(busy: Boolean) {
        pickButton.isEnabled = !busy
        playButton.isEnabled = !busy && currentGameRoot() != null
        progress.visibility = if (busy) View.VISIBLE else View.GONE
        progressText.visibility = if (busy) View.VISIBLE else View.GONE
        progress.progress = 0
        progressText.text = ""
    }

    private fun reportProgress(fraction: Float) {
        runOnUiThread {
            val pct = (fraction * 100).toInt().coerceIn(0, 100)
            progress.progress = pct * 10
            progressText.text = "Extrayendo… $pct %"
        }
    }

    private fun importZip(uri: Uri) {
        status.text = "Extrayendo… no cierres la app."
        setBusy(true)
        val skip = skipCheck.isChecked
        thread {
            // Se extrae en una carpeta temporal. La copia anterior solo se borra cuando la nueva está completa,
            // así un ZIP roto o una interrupción no deja la app sin datos.
            val staging = File(filesDir, "postal2_import")
            try {
                val total = contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize } ?: -1L
                if (staging.exists()) staging.deleteRecursively()
                staging.mkdirs()
                val destPath = staging.canonicalPath + File.separator

                val input = contentResolver.openInputStream(uri)
                    ?: throw IllegalStateException("No se pudo abrir el ZIP")
                // Cuenta los bytes del ZIP que se van leyendo: así el progreso es sobre el archivo real.
                val counted = CountingStream(input)
                var lastPct = -1
                ZipInputStream(counted).use { zin ->
                    while (true) {
                        val entry = zin.nextEntry ?: break
                        // Algunos ZIP hechos en Windows guardan rutas con "\\"; en Linux eso sería un solo nombre de archivo.
                        val name = entry.name.replace('\\', '/')
                        if (skip && isOptional(name)) {
                            zin.closeEntry()
                            continue
                        }
                        val out = File(staging, name).canonicalFile
                        // Protección contra "zip slip": nada puede salir de la carpeta de destino.
                        if (out.path.startsWith(destPath)) {
                            if (entry.isDirectory) {
                                out.mkdirs()
                            } else {
                                out.parentFile?.mkdirs()
                                out.outputStream().use { zin.copyTo(it) }
                            }
                        }
                        zin.closeEntry()

                        if (total > 0) {
                            val pct = (counted.count * 100 / total).toInt().coerceIn(0, 100)
                            if (pct != lastPct) {
                                lastPct = pct
                                reportProgress(counted.count.toFloat() / total)
                            }
                        }
                    }
                }

                val found = findGameRoot(staging)
                    ?: throw IllegalStateException(
                        "El ZIP no es una copia completa: faltan System/Core.u, System/Engine.u, System/Postal2.ini (o Default.ini) o Maps/."
                    )

                val root = found
                canonicalizeNames(root)

                // La importación está completa: ahora sí se reemplaza la copia anterior.
                val finalDir = extractDir()
                if (finalDir.exists()) finalDir.deleteRecursively()
                if (!staging.renameTo(finalDir)) throw IllegalStateException("No se pudo mover los datos extraídos")
                val finalRoot = if (root == staging) finalDir else File(finalDir, root.relativeTo(staging).path)
                gameRootFile().writeText(finalRoot.absolutePath)
                runOnUiThread {
                    setBusy(false)
                    refresh("Datos importados.")
                }
            } catch (e: Throwable) {
                // Throwable, no Exception: si no, un OutOfMemoryError dejaría la pantalla bloqueada en "Extrayendo…".
                staging.deleteRecursively()
                runOnUiThread {
                    setBusy(false)
                    refresh("Error: ${e.message ?: e.javaClass.simpleName}")
                }
            }
        }
    }

    /// Carpetas que el motor no necesita para el juego base: expansiones (si no las tienes, no se usan)
    /// y caché. Movies se mantiene: las cinemáticas la usan.
    private val optionalDirs = setOf("paradise lost", "sharethepain", "emptysteamdepot", "cache")

    private fun isOptional(name: String): Boolean =
        name.split('/', '\\').any { it.lowercase(Locale.ROOT) in optionalDirs }

    /// Busca la carpeta que contiene System/ y Maps/ (hasta 4 niveles, porque el ZIP suele traer una carpeta envolvente).
    private fun findGameRoot(dir: File): File? =
        dir.walkTopDown().maxDepth(4).firstOrNull { isUsableGameRoot(it) }
}

/// Stream que cuenta los bytes leídos. Sirve para calcular el progreso de la extracción.
private class CountingStream(input: InputStream) : FilterInputStream(input) {
    var count: Long = 0
        private set

    override fun read(): Int {
        val r = super.read()
        if (r >= 0) count++
        return r
    }

    override fun read(b: ByteArray, off: Int, len: Int): Int {
        val r = super.read(b, off, len)
        if (r > 0) count += r
        return r
    }
}
