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
    private const val MODEL = "mistral-small-latest"

    private val client = OkHttpClient.Builder()
        .connectTimeout(30, TimeUnit.SECONDS)
        .readTimeout(90, TimeUnit.SECONDS)
        .build()

    @Throws(IOException::class)
    fun chat(apiKey: String, messages: JSONArray): String {
        require(URL.startsWith("https://")) { "HTTPS uniquement, jamais de clair sur le réseau" }
        val key = apiKey.trim()
        require(key.isNotEmpty()) { "clé API vide" }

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
            return JSONObject(text)
                .getJSONArray("choices")
                .getJSONObject(0)
                .getJSONObject("message")
                .getString("content")
        }
    }
}
