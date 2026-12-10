import { resolve } from 'node:path'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  resolve: { alias: { '@shared': resolve(__dirname, 'src/shared') } },
  test: { include: ['tests/engine/**/*.test.ts'], environment: 'node', testTimeout: 180000, hookTimeout: 180000, fileParallelism: false }
})
