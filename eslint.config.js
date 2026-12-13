import js from "@eslint/js"
import prettier from "eslint-config-prettier"
import globals from "globals"
import tseslint from "typescript-eslint"

export default [
  { ignores: ["dist/**", "node_modules/**", ".yarn/**"] },
  {
    files: ["**/*.{js,mjs,ts}"],
    languageOptions: { globals: globals.node },
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  prettier,
  { rules: { curly: ["error", "all"] } },
]
