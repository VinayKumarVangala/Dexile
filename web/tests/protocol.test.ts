import { describe, expect, test } from "vitest";
import clientInvalid from "../../protocol/examples/v1/client-invalid.json";
import clientValid from "../../protocol/examples/v1/client-valid.json";
import hostInvalid from "../../protocol/examples/v1/host-invalid.json";
import hostValid from "../../protocol/examples/v1/host-valid.json";
import {
  parseHostMessage,
  ProtocolError,
  serializeClientMessage,
  type Message,
} from "../src/protocol";

const send = (message: unknown) => serializeClientMessage(message as Message);
const receive = (message: unknown) => parseHostMessage(JSON.stringify(message));

describe("shared examples", () => {
  test.each(clientValid)("sends $name", ({ message }) => {
    expect(JSON.parse(send(message))).toEqual(message);
  });
  test.each(clientInvalid)("refuses to send $name", ({ message }) => {
    expect(() => send(message)).toThrow(ProtocolError);
  });
  test.each(hostValid)("receives $name", ({ message }) => {
    expect(receive(message)).toEqual(message);
  });
  test.each(hostInvalid)("rejects $name", ({ message }) => {
    expect(() => receive(message)).toThrow(ProtocolError);
  });
});

test("errors do not reveal message content", () => {
  expect(() => parseHostMessage("s3cret-marker")).toThrow(
    /^The host sent text that is not JSON$/,
  );
});
