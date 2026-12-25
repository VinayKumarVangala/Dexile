package dev.dexile.app

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.lifecycle.lifecycleScope
import dev.dexile.app.ui.DexileApp
import dev.dexile.app.ui.DexileTheme
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val model: MainViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        lifecycleScope.launch {
            // A locked phone would end the session in the middle of a task.
            model.link.collect {
                val keepOn = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
                if (it is Link.Connected) window.addFlags(keepOn) else window.clearFlags(keepOn)
            }
        }
        setContent {
            DexileTheme { DexileApp(model) }
        }
    }
}
