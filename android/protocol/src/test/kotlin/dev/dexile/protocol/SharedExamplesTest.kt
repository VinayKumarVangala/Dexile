package dev.dexile.protocol

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SharedExamplesTest {
    private val root = File(System.getProperty("dexile.protocol"))

    private fun read(path: String) = Json.parseToJsonElement(root.resolve(path).readText())

    private fun examples(name: String): List<Pair<String, JsonElement>> =
        read("examples/v1/$name.json")
            .jsonArray
            .map {
                it.jsonObject
                    .getValue("name")
                    .jsonPrimitive.content to it.jsonObject.getValue("message")
            }.also { assertTrue(it.isNotEmpty()) }

    private fun check(
        codec: MessageCodec<*>,
        side: String,
    ) {
        fun <M : Any> roundTrip(
            typed: MessageCodec<M>,
            text: String,
        ) = typed.encode(typed.decode(text))

        for ((name, message) in examples("$side-valid")) {
            assertEquals(message, Json.parseToJsonElement(roundTrip(codec, message.toString())), name)
        }
        for ((name, message) in examples("$side-invalid")) {
            assertFailsWith<ProtocolException>("accepted: $name") { codec.decode(message.toString()) }
        }
        val expected =
            read("schemas/v1/$side-message.schema.json")
                .jsonObject
                .getValue("oneOf")
                .jsonArray
                .map {
                    it.jsonObject
                        .getValue("title")
                        .jsonPrimitive.content
                }
        assertEquals(expected, codec.types)
    }

    @Test
    fun `client messages match the shared examples`() = check(MessageCodec.client, "client")

    @Test
    fun `host messages match the shared examples`() = check(MessageCodec.host, "host")

    @Test
    fun `key names match the schema`() {
        val keys =
            read("schemas/v1/input.schema.json")
                .jsonObject
                .getValue("\$defs")
                .jsonObject
                .getValue("keyboard.key")
                .jsonObject
                .getValue("properties")
                .jsonObject
                .getValue("key")
                .jsonObject
                .getValue("enum")
                .jsonArray
                .map { it.jsonPrimitive.content }
        assertEquals(keys.toSet(), Key.names)
    }

    @Test
    fun `malformed text is rejected without quoting it`() {
        for (text in listOf("", "{", "s3cret", """{"v":1,"type":"s3cret","payload":{}}""")) {
            val error = assertFailsWith<ProtocolException> { MessageCodec.host.decode(text) }
            assertFalse("s3cret" in error.stackTraceToString())
        }
    }

    @Test
    fun `toString hides private text`() {
        assertFalse("s3cret" in TypeText(KeyboardText("s3cret")).toString())
        assertFalse("s3cret" in ClipboardHostResult(ClipboardText("s3cret")).toString())
    }
}
