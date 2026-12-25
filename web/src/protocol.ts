import { Validator, type Schema } from "@cfworker/json-schema";
import client from "../../protocol/schemas/v1/client-message.schema.json";
import clipboard from "../../protocol/schemas/v1/clipboard.schema.json";
import common from "../../protocol/schemas/v1/common.schema.json";
import error from "../../protocol/schemas/v1/error.schema.json";
import host from "../../protocol/schemas/v1/host-message.schema.json";
import input from "../../protocol/schemas/v1/input.schema.json";
import pairing from "../../protocol/schemas/v1/pairing.schema.json";
import session from "../../protocol/schemas/v1/session.schema.json";
import transfer from "../../protocol/schemas/v1/transfer.schema.json";

export interface Message {
  v: 1;
  type: string;
  id?: string;
  re?: string;
  payload: Record<string, unknown>;
}

function createValidator(schema: unknown): Validator {
  const validator = new Validator(schema as Schema, "2020-12");
  for (const shared of [
    common,
    session,
    pairing,
    input,
    clipboard,
    transfer,
    error,
  ]) {
    validator.addSchema(shared as unknown as Schema);
  }
  return validator;
}

const clientValidator = createValidator(client);
const hostValidator = createValidator(host);

/** Thrown without the message content, which may be private. */
export class ProtocolError extends Error {
  override name = "ProtocolError";
}

/** Reads a message from the host. Throws ProtocolError if it is not valid. */
export function parseHostMessage(text: string): Message {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new ProtocolError("The host sent text that is not JSON");
  }
  if (!hostValidator.validate(value).valid) {
    throw new ProtocolError("The host sent an invalid message");
  }
  return value as Message;
}

/** Writes a message for the host. Throws ProtocolError if it is not valid. */
export function serializeClientMessage(message: Message): string {
  if (!clientValidator.validate(message).valid) {
    throw new ProtocolError("The message does not follow the protocol");
  }
  return JSON.stringify(message);
}
