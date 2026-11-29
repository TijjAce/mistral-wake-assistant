package com.vibe.mistralwakeassistant

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.view.MotionEvent
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale

class MainActivity : AppCompatActivity(), TextToSpeech.OnInitListener {

    private lateinit var statusText: TextView
    private lateinit var logText: TextView
    private lateinit var logScroll: ScrollView
    private lateinit var apiKeyInput: EditText
    private lateinit var wakeWordInput: EditText
    private lateinit var toggleWakeBtn: Button
    private lateinit var talkBtn: Button
    private lateinit var listeningText: TextView
    private lateinit var messageInput: EditText
    private lateinit var sendBtn: Button

    private var tts: TextToSpeech? = null
    private val history = JSONArray()
    private val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())

    private var wakeActive = false
    private var wakeRecognizer: SpeechRecognizer? = null
    private var questionRecognizer: SpeechRecognizer? = null
    private var capturing = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        statusText = findViewById(R.id.statusText)
        logText = findViewById(R.id.logText)
        logScroll = findViewById(R.id.logScroll)
        apiKeyInput = findViewById(R.id.apiKeyInput)
        wakeWordInput = findViewById(R.id.wakeWordInput)
        toggleWakeBtn = findViewById(R.id.toggleWakeBtn)
        talkBtn = findViewById(R.id.talkBtn)
        listeningText = findViewById(R.id.listeningText)
        messageInput = findViewById(R.id.messageInput)
        sendBtn = findViewById(R.id.sendBtn)

        history.put(
            JSONObject().put("role", "system").put(
                "content",
                "Tu es un assistant vocal concis et utile. Réponds en français sauf si l'utilisateur demande une autre langue."
            )
        )

        tts = TextToSpeech(this, this)

        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
            != PackageManager.PERMISSION_GRANTED
        ) {
            ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.RECORD_AUDIO), 1001)
        }

        toggleWakeBtn.setOnClickListener {
            if (wakeActive) stopWakeListener() else startWakeListener()
        }

        talkBtn.setOnTouchListener { _, event ->
            when (event.action) {
                MotionEvent.ACTION_DOWN -> { captureQuestion(); true }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> { stopQuestion(); true }
                else -> false
            }
        }

        sendBtn.setOnClickListener {
            val q = messageInput.text.toString()
            messageInput.text.clear()
            if (q.isNotBlank()) ask(q)
        }
    }

    override fun onInit(status: Int) {
        if (status == TextToSpeech.SUCCESS) {
            tts?.language = Locale.FRENCH
        }
    }

    private fun normalize(text: String): String =
        text.lowercase().replace(Regex("[^\\p{L}\\p{N}]+"), " ").trim()

    private fun setStatus(text: String, ok: Boolean = true) {
        statusText.text = text
        statusText.setTextColor(if (ok) 0xFF3ECF8E.toInt() else 0xFFFF5C5C.toInt())
    }

    private fun appendLog(who: String, text: String) {
        val current = logText.text.toString()
        logText.text = if (current.isEmpty()) "$who : $text" else "$current\n\n$who : $text"
        logScroll.post { logScroll.fullScroll(View.FOCUS_DOWN) }
    }

    private fun speak(text: String) {
        try {
            tts?.stop()
            tts?.speak(text, TextToSpeech.QUEUE_FLUSH, null, "mistral-reply")
        } catch (_: Exception) {
        }
    }

    private fun ask(question: String) {
        val q = question.trim()
        if (q.isEmpty()) return
        appendLog("Vous", q)
        history.put(JSONObject().put("role", "user").put("content", q))
        setStatus("Mistral réfléchit…", ok = true)
        val key = apiKeyInput.text.toString()
        if (key.isBlank()) {
            appendLog("Erreur", "Saisissez d'abord la clé API Mistral (champ en haut).")
            setStatus("Clé API manquante", ok = false)
            return
        }
        scope.launch {
            try {
                val answer = withContext(Dispatchers.IO) { MistralClient.chat(key, history) }
                history.put(JSONObject().put("role", "assistant").put("content", answer))
                appendLog("Mistral", answer)
                setStatus("Prêt")
                speak(answer)
            } catch (e: Exception) {
                appendLog("Erreur", e.message ?: e.toString())
                setStatus("Erreur API", ok = false)
            }
        }
    }

    private fun speechIntent(continuous: Boolean): Intent =
        Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, "fr-FR")
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
            putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, if (continuous) 0L else 1500L)
        }

    private fun startWakeListener() {
        if (!SpeechRecognizer.isRecognitionAvailable(this)) {
            setStatus("Reconnaissance vocale indisponible", ok = false)
            return
        }
        wakeActive = true
        toggleWakeBtn.text = "Wake word ON"
        setStatus("Écoute du wake word « ${wakeWordInput.text} »…")
        val recognizer = SpeechRecognizer.createSpeechRecognizer(this).apply {
            setRecognitionListener(object : RecognitionListener {
                override fun onResults(results: Bundle) {
                    val resultsList = results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                    val wake = normalize(wakeWordInput.text.toString())
                    if (wake.isNotEmpty() && resultsList?.any { normalize(it).contains(wake) } == true) {
                        onWakeWordDetected()
                    }
                }
                override fun onError(error: Int) {
                    if (error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT) {
                        if (wakeActive) safeStart(this@apply)
                    }
                }
                override fun onEnd() {
                    if (wakeActive) safeStart(this@apply)
                }
                override fun onReadyForSpeech(params: Bundle) {}
                override fun onBeginningOfSpeech() {}
                override fun onRmsChanged(rmsdB: Float) {}
                override fun onBufferReceived(buffer: ByteArray) {}
                override fun onPartialResults(partialResults: Bundle) {}
                override fun onEvent(eventType: Int, params: Bundle) {}
            })
        }
        wakeRecognizer = recognizer
        safeStart(recognizer)
    }

    private fun safeStart(recognizer: SpeechRecognizer) {
        try {
            recognizer.startListening(speechIntent(continuous = true))
        } catch (_: Exception) {
        }
    }

    private fun stopWakeListener() {
        wakeActive = false
        try {
            wakeRecognizer?.stopListening()
            wakeRecognizer?.destroy()
        } catch (_: Exception) {
        }
        wakeRecognizer = null
        toggleWakeBtn.text = "Wake word OFF"
        if (!capturing) setStatus("Prêt")
    }

    private fun onWakeWordDetected() {
        stopWakeListener()
        setStatus("Wake word détecté — posez votre question…")
        captureQuestion()
    }

    private fun captureQuestion() {
        if (capturing || !SpeechRecognizer.isRecognitionAvailable(this)) return
        capturing = true
        listeningText.visibility = View.VISIBLE
        listeningText.text = "Parlez…"
        val recognizer = SpeechRecognizer.createSpeechRecognizer(this).apply {
            setRecognitionListener(object : RecognitionListener {
                private var finalText = ""
                private var interim = ""
                override fun onResults(results: Bundle) {
                    val list = results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                    if (!list.isNullOrEmpty()) {
                        finalText = list[0]
                        listeningText.text = finalText
                    }
                }
                override fun onPartialResults(partialResults: Bundle) {
                    val list = partialResults.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                    if (!list.isNullOrEmpty()) {
                        interim = list[0]
                        listeningText.text = interim
                    }
                }
                override fun onError(error: Int) {
                    finishCapture()
                }
                override fun onEnd() {
                    val text = (finalText.ifEmpty { interim }).trim()
                    finishCapture()
                    if (text.isNotEmpty()) ask(text)
                }
                override fun onReadyForSpeech(params: Bundle) {}
                override fun onBeginningOfSpeech() {}
                override fun onRmsChanged(rmsdB: Float) {}
                override fun onBufferReceived(buffer: ByteArray) {}
                override fun onEvent(eventType: Int, params: Bundle) {}
            })
        }
        questionRecognizer = recognizer
        try {
            recognizer.startListening(speechIntent(continuous = false))
        } catch (_: Exception) {
            finishCapture()
        }
    }

    private fun stopQuestion() {
        try {
            questionRecognizer?.stopListening()
        } catch (_: Exception) {
        }
    }

    private fun finishCapture() {
        capturing = false
        try {
            questionRecognizer?.destroy()
        } catch (_: Exception) {
        }
        questionRecognizer = null
        listeningText.visibility = View.GONE
        listeningText.text = ""
    }

    override fun onDestroy() {
        super.onDestroy()
        wakeActive = false
        try {
            wakeRecognizer?.destroy()
            questionRecognizer?.destroy()
        } catch (_: Exception) {
        }
        tts?.stop()
        tts?.shutdown()
        scope.cancel()
    }
}
