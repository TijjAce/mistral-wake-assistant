package com.vibe.mistralwakeassistant

import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.util.concurrent.TimeUnit

object MistralClient {

    private const val URL = "https://api.mistral.ai/v1/chat/completions"
    private const val AGENTS_URL = "https://api.mistral.ai/v1/agents"
    private const val AGENT_COMPLETIONS_URL = "https://api.mistral.ai/v1/agents/completions"
    private const val MODEL = "mistral-small-latest"

    private val client = OkHttpClient.Builder()
        .connectTimeout(30, TimeUnit.SECONDS)
        .readTimeout(120, TimeUnit.SECONDS)
        .build()

    @Volatile
    private var webAgentId: String? = null

    @Throws(IOException::class)
    fun chat(apiKey: String, messages: JSONArray, webSearch: Boolean = false): String {
        require(URL.startsWith("https://")) { "HTTPS uniquement, jamais de clair sur le réseau" }
        require(AGENTS_URL.startsWith("https://")) { "HTTPS uniquement" }
        require(AGENT_COMPLETIONS_URL.startsWith("https://")) { "HTTPS uniquement" }
        val key = apiKey.trim()
        require(key.isNotEmpty()) { "clé API vide" }

        if (webSearch) return agentChat(key, messages)

        val body = JSONObject()
            .put("model", MODEL)
            .put("messages", messages)
            .put("temperature", 0.7)

        val request = Request.Builder()
            .url(URL)
            .header("Authorization", "Bearer $key")
            .post(body.toString().toRequestBody("application/json".toMediaType()))
            .build()

        client.newCall(request).execute().use { response ->
            val text = response.body?.string().orEmpty()
            if (!response.isSuccessful) {
                throw IOException("API Mistral ${response.code}: $text")
            }
            return extractText(JSONObject(text).getJSONArray("choices").getJSONObject(0).getJSONObject("message").get("content"))
        }
    }

    /// Chat via l'agent Mistral équipé de l'outil web_search (prix, actus, etc.).
    @Throws(IOException::class)
    private fun agentChat(key: String, messages: JSONArray): String {
        val agentId = webAgentId ?: createWebAgent(key).also { webAgentId = it }
        val body = JSONObject()
            .put("agent_id", agentId)
            .put("messages", messages)
        val request = Request.Builder()
            .url(AGENT_COMPLETIONS_URL)
            .header("Authorization", "Bearer $key")
            .post(body.toString().toRequestBody("application/json".toMediaType()))
            .build()
        client.newCall(request).execute().use { response ->
            val text = response.body?.string().orEmpty()
            if (!response.isSuccessful) throw IOException("Agent web ${response.code}: $text")
            return extractText(JSONObject(text).getJSONArray("choices").getJSONObject(0).getJSONObject("message").get("content"))
        }
    }

    @Throws(IOException::class)
    private fun createWebAgent(key: String): String {
        val body = JSONObject()
            .put("model", MODEL)
            .put("name", "wake-assistant-web")
            .put(
                "instructions",
                "Tu es un assistant vocal concis. Pour les prix, disponibilités, actualités ou faits récents, utilise OBLIGATOIREMENT l'outil web_search, puis réponds en français en citant les sources (URL). Sinon réponds directement."
            )
            .put("tools", JSONArray().put(JSONObject().put("type", "web_search")))
        val request = Request.Builder()
            .url(AGENTS_URL)
            .header("Authorization", "Bearer $key")
            .post(body.toString().toRequestBody("application/json".toMediaType()))
            .build()
        client.newCall(request).execute().use { response ->
            val text = response.body?.string().orEmpty()
            if (!response.isSuccessful) throw IOException("Création agent ${response.code}: $text")
            return JSONObject(text).getString("id")
        }
    }

    private fun extractText(content: Any): String = when (content) {
        is String -> content
        is JSONArray -> content.joinToString("\n") { block ->
            val b = block as JSONObject
            when (b.optString("type")) {
                "text" -> b.optString("text")
                "tool_reference" -> "[source : ${b.optString("title").ifEmpty { b.optString("url") }}]"
                else -> ""
            }
        }
        else -> content.toString()
    }
}
