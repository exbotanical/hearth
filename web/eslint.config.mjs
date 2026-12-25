import { fileURLToPath } from 'node:url'

import { includeIgnoreFile } from '@eslint/compat'
import exbotanical from '@exbotanical/eslint-config'

const gitignore = fileURLToPath(new URL('../.gitignore', import.meta.url))

export default exbotanical(
  { vue: true, typescript: { tsconfigPath: './tsconfig.app.json' } },
  includeIgnoreFile(gitignore),
  // The build is committed, so the ignore file does not name it.
  { ignores: ['dist/**'] },
  // Vue escapes interpolated text; v-html would render a unit's name as markup.
  { rules: { 'vue/no-v-html': 'error' } },
  // The API's field names are snake_case, as the Rust server names them.
  { rules: { camelcase: ['error', { properties: 'never', ignoreImports: true }] } },
)
