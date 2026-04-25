import { defineConfig } from "tsdown";

export default defineConfig({
  entry:   ["src/index.ts"],
  format:  ["esm", "cjs"],
  dts:     true,          // emit .d.ts declarations
  clean:   true,          // wipe dist/ before each build
  treeshake: true,
  sourcemap: true,
  target:  "es2020",      // broad runtime compat
  external: [],           // zero runtime deps — fetch is built-in
});
