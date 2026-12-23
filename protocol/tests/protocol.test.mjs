import assert from "node:assert/strict";
import { createHash, createHmac, createPublicKey, verify } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import Ajv from "ajv/dist/2020.js";

const root = new URL("../", import.meta.url);
const schemaDir = new URL("schemas/v1/", root);
const readJson = (path) => JSON.parse(readFileSync(new URL(path, root), "utf8"));

const ajv = new Ajv({ strict: true, strictRequired: false, allErrors: true });
const schemas = new Map(
  readdirSync(schemaDir).map((file) => [file, readJson(`schemas/v1/${file}`)]),
);
for (const schema of schemas.values()) ajv.addSchema(schema);

const messageTypes = (side) =>
  schemas.get(`${side}-message.schema.json`).oneOf.map((entry) => entry.title);

for (const side of ["client", "host"]) {
  const validate = ajv.getSchema(schemas.get(`${side}-message.schema.json`).$id);
  const valid = readJson(`examples/v1/${side}-valid.json`);
  const invalid = readJson(`examples/v1/${side}-invalid.json`);

  for (const { name, message } of valid) {
    test(`${side} accepts: ${name}`, () => {
      assert.ok(validate(message), ajv.errorsText(validate.errors));
    });
  }
  for (const { name, message } of invalid) {
    test(`${side} rejects: ${name}`, () => assert.equal(validate(message), false));
  }
  test(`every ${side} message type has a valid example`, () => {
    const seen = new Set(valid.map(({ message }) => message.type));
    assert.deepEqual(messageTypes(side).filter((type) => !seen.has(type)), []);
  });
}

test("protocol.md documents every message type and error code", () => {
  const doc = readFileSync(new URL("../docs/architecture/protocol.md", root), "utf8");
  const names = [
    ...messageTypes("client"),
    ...messageTypes("host"),
    ...schemas.get("common.schema.json").$defs.error_code.enum,
  ];
  assert.deepEqual(names.filter((name) => !doc.includes(`\`${name}\``)), []);
});

test("cryptographic vectors match the documented constructions", () => {
  const vectors = readJson("examples/v1/crypto-vectors.json");
  const { expected } = vectors;
  const bytes = (value) => Buffer.from(value, "base64url");
  const label = (value) => Buffer.from(`${value}\0`, "ascii");
  const sha256 = (...parts) => createHash("sha256").update(Buffer.concat(parts)).digest();

  const host = bytes(vectors.host_fingerprint);
  const device = bytes(vectors.device_public_key);
  const challenge = bytes(vectors.challenge);
  const hostNonce = bytes(vectors.host_nonce);
  const clientNonce = bytes(vectors.client_nonce);

  assert.deepEqual(sha256(bytes(vectors.host_spki_der)), host);
  assert.deepEqual(
    sha256(label("dexile-commit-v1"), host, device, hostNonce),
    bytes(expected.commitment),
  );
  const code = sha256(label("dexile-code-v1"), host, device, clientNonce, hostNonce);
  assert.equal(
    String(code.readUInt32BE(0) % 1_000_000).padStart(6, "0"),
    expected.confirmation_code,
  );
  assert.deepEqual(
    createHmac("sha256", bytes(vectors.pairing_token))
      .update(Buffer.concat([label("dexile-token-v1"), host, challenge, device]))
      .digest(),
    bytes(expected.token_proof),
  );

  const pairingInput = Buffer.concat([label("dexile-pair-v1"), host, challenge, device]);
  const sessionInput = Buffer.concat([
    label("dexile-session-v1"), host, challenge, bytes(vectors.device_id),
  ]);
  assert.deepEqual(pairingInput, bytes(expected.pairing_signature_input));
  assert.deepEqual(sessionInput, bytes(expected.session_signature_input));

  const key = createPublicKey({
    format: "jwk",
    key: {
      kty: "EC",
      crv: "P-256",
      x: device.subarray(1, 33).toString("base64url"),
      y: device.subarray(33).toString("base64url"),
    },
  });
  const check = (input, signature) =>
    verify("sha256", input, { key, dsaEncoding: "ieee-p1363" }, bytes(signature));
  assert.ok(check(pairingInput, expected.pairing_signature));
  assert.ok(check(sessionInput, expected.session_signature));
  assert.equal(check(sessionInput, expected.pairing_signature), false);
});
