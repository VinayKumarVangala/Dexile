import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // The protocol schemas live outside this folder.
  server: { fs: { allow: [".", "../protocol"] } },
  test: { include: ["tests/**/*.test.ts"] },
});
