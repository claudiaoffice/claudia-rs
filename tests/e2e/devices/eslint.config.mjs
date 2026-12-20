// The device harness's linter (coding standards §1): ESLint's and typescript-eslint's recommended sets, type-checked,
// without stylistic rules, as the web app has it.
import js from '@eslint/js'
import tseslint from 'typescript-eslint'

export default tseslint.config(
  { ignores: ['node_modules/', 'test-results/', 'playwright-report/', 'eslint.config.mjs'] },
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  { languageOptions: { parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname } } },
)
